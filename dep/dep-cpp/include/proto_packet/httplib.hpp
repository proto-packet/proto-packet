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

/// Gets the pattern of httplib of each path under the `name` of a service. (ex: `/a\.B/.*` of `a.B`)
inline std::string httplib_pattern(std::string_view name) {
    std::string pattern = "/";
    for (const char c : name) {
        if (httplib_regex_chars.find(c) != std::string_view::npos) {
            pattern += '\\';
        }
        pattern += c;
    }
    pattern += "/.*";
    return pattern;
}

/// Gets the [HttpRequest] of the `request` of httplib, whose views of its headers go in the `headers`.
inline HttpRequest httplib_request(const httplib::Request& request,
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
        .body = Bytes(reinterpret_cast<const std::uint8_t*>(request.body.data()),
                      request.body.size()),
    };
}

/// Sets the status, the `Content-Type` & the body of the `response` of httplib to the `found` one.
inline void set_httplib_response(httplib::Response& response, const HttpResponse& found) {
    response.status = found.status;
    response.set_content(std::string(found.body.begin(), found.body.end()),
                         std::string(found.content_type));
}

} // namespace proto_packet::detail

namespace proto_packet {

/// Serves the calls of the `service` on the httplib `server`, once the `authorizer` authorizes them.
///
/// # Note
/// - Each request under `/{name}/` goes through `handle_http`, so another method of a call is `405`. (ex: `GET`)
/// - The method, the path, the query, the headers & the body of a request are its [HttpRequest].
/// - The `server` holds a reference to the `service`, which outlives it, & a copy of the `authorizer`.
/// - The server calls the service & the authorizer on many threads at once.
/// - A server serves many services, each under its own name.
/// - The body limit is httplib's, which `set_payload_max_length` sets.
template <typename Context, typename A>
    requires std::copy_constructible<A> &&
             std::is_invocable_r_v<ServiceResult<Context>, const A&, std::string_view,
                                   std::string_view, const HttpRequest&>
void serve(httplib::Server& server, const Service<Context>& service, A authorizer) {
    const httplib::Server::Handler handler =
        [&service, authorizer = std::move(authorizer)](const httplib::Request& request,
                                                       httplib::Response& response) {
            std::vector<HttpHeader> headers;
            const HttpRequest found = detail::httplib_request(request, headers);
            detail::set_httplib_response(response, handle_http(service, authorizer, found));
        };
    const std::string pattern = detail::httplib_pattern(service.name());
    server.Get(pattern, handler);
    server.Post(pattern, handler);
    server.Put(pattern, handler);
    server.Patch(pattern, handler);
    server.Delete(pattern, handler);
    server.Options(pattern, handler);
}

/// Serves the calls of the `service` on the httplib `server`, which has no context.
///
/// # Note
/// - It is the `serve` of an authorizer that authorizes every call.
inline void serve(httplib::Server& server, const Service<>& service) {
    const auto authorize_all = [](std::string_view, std::string_view, const HttpRequest&) {
        return std::monostate();
    };
    serve(server, service, authorize_all);
}

} // namespace proto_packet
