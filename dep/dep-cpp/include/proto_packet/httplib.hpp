#pragma once

#include <concepts>
#include <cstddef>
#include <cstdint>
#include <optional>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>
#include <variant>
#include <vector>

#include <httplib.h>

#include <proto_packet/detail/bytes.hpp>
#include <proto_packet/service/format.hpp>
#include <proto_packet/service/http.hpp>
#include <proto_packet/service/service.hpp>
#include <proto_packet/service/service_result.hpp>

namespace proto_packet::detail {

/// The chars of a pattern of httplib that are special in a regex.
inline constexpr std::string_view httplib_regex_chars = R"(.^$|()[]{}*+?\)";

/// Escapes regex metacharacters in `text` for an httplib route pattern.
inline std::string httplib_escape(std::string_view text) {
    std::string pattern;
    pattern.reserve(text.size());
    for (const char c : text) {
        if (httplib_regex_chars.find(c) != std::string_view::npos) {
            pattern += '\\';
        }
        pattern += c;
    }
    return pattern;
}

/// Gets the exact httplib route pattern for `call` of `service`. (ex: `/a\.B/greet`)
inline std::string httplib_call_pattern(std::string_view service, std::string_view call) {
    return "/" + httplib_escape(service) + "/" + httplib_escape(call);
}

/// Gets the [HttpRequest] of the `request` of httplib without its body.
inline HttpRequest httplib_request_head(const httplib::Request& request,
                                        std::vector<HttpHeader>& headers) {
    std::optional<std::string_view> content_type;
    headers.reserve(request.headers.size());
    for (const auto& [name, value] : request.headers) {
        headers.push_back({.name = name, .value = value});
        if (!content_type && equal_ignoring_ascii_case(name, "Content-Type")) {
            content_type = value;
        }
    }
    const std::string_view target = request.target;
    const std::size_t query = target.find('?');
    return {
        .method = request.method,
        .path = request.path,
        .query = query == std::string_view::npos ? std::string_view() : slice(target, query + 1),
        .content_type = content_type,
        .headers = headers,
        .body = {},
    };
}

/// Checks if the `Content-Length` header of `request` exceeds `limit`.
inline bool content_length_too_large(const httplib::Request& request, std::size_t limit) noexcept {
    if (limit == 0) {
        return false;
    }
    for (const auto& [name, value] : request.headers) {
        if (!equal_ignoring_ascii_case(name, "Content-Length")) {
            continue;
        }
        std::string_view text = value;
        while (!text.empty() && (text.front() == ' ' || text.front() == '\t')) {
            text.remove_prefix(1);
        }
        if (text.empty() || text.front() < '0' || text.front() > '9') {
            return false;
        }
        std::size_t parsed = 0;
        for (const char c : text) {
            if (c < '0' || c > '9') {
                break;
            }
            const auto digit = static_cast<std::size_t>(c - '0');
            if (parsed > (limit - digit) / 10) {
                return true;
            }
            parsed = parsed * 10 + digit;
        }
        return parsed > limit;
    }
    return false;
}

/// Sets the status, the `Content-Type`, and the body of the `response` of httplib to the `found` one.
inline void set_httplib_response(httplib::Response& response, const HttpResponse& found,
                                 bool close_connection = false) {
    response.status = found.status;
    if (found.status == 405) {
        response.set_header("Allow", "POST");
    }
    if (close_connection) {
        response.set_header("Connection", "close");
    }
    response.set_content(std::string(found.body.begin(), found.body.end()),
                         std::string(found.content_type));
}

} // namespace proto_packet::detail

namespace proto_packet {

/// The default maximum request body size in bytes for `serve`.
inline constexpr std::size_t default_body_limit = std::size_t{2} << 20;

/// Serves the calls of the `service` on the httplib `server`, once the `authorizer` authorizes them.
///
/// # Note
/// - Route, method, authorization, and format are checked before reading the request body.
/// - A `405` response includes `Allow: POST`.
/// - A body larger than `body_limit` fails with `413 Content Too Large`.
/// - Pass `0` for `body_limit` to use `default_body_limit`.
/// - The `server` holds a reference to the `service`, which outlives it, and a copy of the `authorizer`.
/// - The server calls the service and the authorizer on many threads at once.
/// - A server serves many services, each under its own name.
template <typename Context, typename A>
    requires std::copy_constructible<A> &&
             std::is_invocable_r_v<ServiceResult<Context>, const A&, std::string_view,
                                   std::string_view, const HttpRequest&>
void serve(httplib::Server& server, const Service<Context>& service, A authorizer,
           std::size_t body_limit = default_body_limit) {
    const std::size_t limit = body_limit == 0 ? default_body_limit : body_limit;
    const httplib::Server::Handler method_not_allowed = [](const httplib::Request&,
                                                           httplib::Response& response) {
        detail::set_httplib_response(response, http_response(ServiceErrorReason::MethodNotAllowed));
    };
    const httplib::Server::HandlerWithContentReader method_not_allowed_body =
        [](const httplib::Request&, httplib::Response& response, const httplib::ContentReader&) {
            detail::set_httplib_response(
                response, http_response(ServiceErrorReason::MethodNotAllowed), true);
        };
    const httplib::Server::HandlerWithContentReader post_handler =
        [&service, authorizer = std::move(authorizer),
         limit](const httplib::Request& request, httplib::Response& response,
                const httplib::ContentReader& content_reader) {
            const std::optional<std::string_view> call = detail::path_call(service, request.path);
            if (!call) {
                detail::set_httplib_response(response, http_response(ServiceErrorReason::NotFound),
                                             true);
                return;
            }
            std::vector<HttpHeader> headers;
            const HttpRequest head = detail::httplib_request_head(request, headers);
            try {
                const ServiceResult<Context> context =
                    std::invoke(authorizer, service.name(), *call, head);
                if (!context) {
                    detail::set_httplib_response(response, http_response(context.error()), true);
                    return;
                }
                const std::optional<Format> format =
                    detail::call_format(head.query, head.content_type);
                if (!format) {
                    detail::set_httplib_response(
                        response, http_response(ServiceErrorReason::UnsupportedMediaType), true);
                    return;
                }
                if (detail::content_length_too_large(request, limit)) {
                    response.status = 413;
                    response.set_header("Connection", "close");
                    response.set_content("Content Too Large", std::string(error_content_type));
                    return;
                }
                std::vector<std::uint8_t> body;
                bool too_large = false;
                const bool ok = content_reader([&](const char* data, std::size_t len) {
                    if (len > limit - body.size()) {
                        too_large = true;
                        body.clear();
                        body.shrink_to_fit();
                        return false;
                    }
                    body.insert(body.end(), reinterpret_cast<const std::uint8_t*>(data),
                                reinterpret_cast<const std::uint8_t*>(data) + len);
                    return true;
                });
                if (too_large) {
                    response.status = 413;
                    response.set_header("Connection", "close");
                    response.set_content("Content Too Large", std::string(error_content_type));
                    return;
                }
                if (!ok) {
                    if (response.status <= 0) {
                        response.status = 400;
                        response.set_content("Bad Request", std::string(error_content_type));
                    }
                    response.set_header("Connection", "close");
                    return;
                }
                ServiceResult<std::vector<std::uint8_t>> result =
                    service.handle(*context, *call, *format, body);
                if (!result) {
                    detail::set_httplib_response(response, http_response(result.error()));
                    return;
                }
                detail::set_httplib_response(response,
                                             {.status = 200,
                                              .content_type = media_type(*format),
                                              .body = std::move(*result)});
            } catch (...) {
                detail::set_httplib_response(
                    response, http_response(ServiceErrorReason::InternalServerError), true);
            }
        };
    for (const std::string_view call : service.calls()) {
        const std::string pattern = detail::httplib_call_pattern(service.name(), call);
        server.Get(pattern, method_not_allowed);
        server.Post(pattern, post_handler);
        server.Put(pattern, method_not_allowed_body);
        server.Patch(pattern, method_not_allowed_body);
        server.Delete(pattern, method_not_allowed_body);
        server.Options(pattern, method_not_allowed);
    }
}

/// Serves the calls of the `service` on the httplib `server`, which has no context.
///
/// # Note
/// - It is the `serve` of an authorizer that authorizes every call.
inline void serve(httplib::Server& server, const Service<>& service,
                  std::size_t body_limit = default_body_limit) {
    const auto authorize_all = [](std::string_view, std::string_view, const HttpRequest&) {
        return std::monostate();
    };
    serve(server, service, authorize_all, body_limit);
}

} // namespace proto_packet
