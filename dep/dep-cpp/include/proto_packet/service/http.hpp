#pragma once

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <functional>
#include <optional>
#include <span>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>
#include <variant>
#include <vector>

#include <proto_packet/detail/bytes.hpp>
#include <proto_packet/service/format.hpp>
#include <proto_packet/service/service.hpp>
#include <proto_packet/service/service_error.hpp>
#include <proto_packet/service/service_result.hpp>

namespace proto_packet {

/// A header of an HTTP request.
struct HttpHeader {
    /// The name, in any case. (ex: `Authorization`)
    std::string_view name;

    /// The value.
    std::string_view value;
};

/// An HTTP request of a call of a service.
struct HttpRequest {
    /// The method. (ex: `POST`)
    std::string_view method;

    /// The path, without the query. (ex: `/services.Greeter/greet`)
    std::string_view path;

    /// The query, without its `?`, which is empty when there is none. (ex: `fmt=json`)
    std::string_view query;

    /// The `Content-Type` header, if the request has one.
    std::optional<std::string_view> content_type;

    /// The other headers, which an authorizer can read. (ex: `Authorization`)
    std::span<const HttpHeader> headers;

    /// The body.
    Bytes body;

    /// Gets the value of the first of the `headers` with the `name`, whose case is ignored.
    std::optional<std::string_view> header(std::string_view name) const noexcept {
        for (const HttpHeader& found : headers) {
            if (detail::equal_ignoring_ascii_case(found.name, name)) {
                return found.value;
            }
        }
        return std::nullopt;
    }
};

/// An HTTP response of a call of a service.
struct HttpResponse {
    /// The status code. (ex: `200`)
    std::uint16_t status = 0;

    /// The `Content-Type` header. (ex: `application/json`)
    std::string_view content_type;

    /// The body.
    std::vector<std::uint8_t> body;
};

/// The `Content-Type` of an error, whose body is its text.
inline constexpr std::string_view error_content_type = "text/plain; charset=utf-8";

} // namespace proto_packet

namespace proto_packet::detail {

/// The start of the query parameter with the name of the format of a call.
inline constexpr std::string_view format_param_prefix = "fmt=";

/// Gets the call of the `service` that the `path` is the path of. (ex: `greet` of `/a.B/greet`)
template <typename S>
std::optional<std::string_view> path_call(const S& service, std::string_view path) {
    const std::string_view name = service.name();
    if (slice(path, 0, 1) != "/" || slice(path, 1, name.size()) != name ||
        slice(path, name.size() + 1, 1) != "/") {
        return std::nullopt;
    }
    const std::string_view call = slice(path, name.size() + 2);
    const std::span<const std::string_view> calls = service.calls();
    if (std::ranges::find(calls, call) == calls.end()) {
        return std::nullopt;
    }
    return call;
}

/// Gets the value of the `fmt` parameter of the `query`, if it has one.
inline std::optional<std::string_view> format_param(std::string_view query) noexcept {
    while (true) {
        const std::size_t end = query.find('&');
        const std::string_view param = slice(query, 0, end);
        if (param.starts_with(format_param_prefix)) {
            return slice(param, format_param_prefix.size());
        }
        if (end == std::string_view::npos) {
            return std::nullopt;
        }
        query = slice(query, end + 1);
    }
}

/// Gets the format of a call from the `fmt` parameter of its `query`, or from its `content_type`.
///
/// Returns `std::nullopt` when the format isn't a [Format].
///
/// # Note
/// - The format is binary without either.
/// - A parameter of the content type can have bytes that aren't ASCII, but its media type can't.
inline std::optional<Format> call_format(std::string_view query,
                                         std::optional<std::string_view> content_type) noexcept {
    if (const std::optional<std::string_view> name = format_param(query)) {
        return format_from_name(*name);
    }
    if (!content_type) {
        return Format::Binary;
    }
    const std::string_view media_type = slice(*content_type, 0, content_type->find(';'));
    if (!std::ranges::all_of(media_type, [](char c) {
            return static_cast<unsigned char>(c) < 0x80;
        })) {
        return std::nullopt;
    }
    return format_from_media_type(media_type);
}

} // namespace proto_packet::detail

namespace proto_packet {

/// Gets the HTTP response of the `error`: its status, with its reason phrase and its message.
inline HttpResponse http_response(const ServiceError& error) {
    std::string text(reason_phrase(error.reason()));
    const std::optional<std::string>& message = error.message();
    if (message) {
        text += ": ";
        text += *message;
    }
    return {
        .status = status_code(error.reason()),
        .content_type = error_content_type,
        .body = std::vector<std::uint8_t>(text.begin(), text.end()),
    };
}

} // namespace proto_packet

namespace proto_packet::detail {

/// Gets the HTTP response of the `result` of a call in the `format`.
inline HttpResponse http_result(Format format, ServiceResult<std::vector<std::uint8_t>> result) {
    if (!result) {
        return http_response(result.error());
    }
    return {
        .status = 200,
        .content_type = media_type(format),
        .body = std::move(*result),
    };
}

} // namespace proto_packet::detail

namespace proto_packet {

/// Handles the HTTP `request` of a call of the `service`, once the `authorizer` authorizes it.
///
/// The `authorizer` gets the context of a call from the name of the service, the name of the call
/// and the `request`. It fails with an error like `Unauthorized` or `Forbidden` for a call that
/// isn't authorized.
///
/// # Note
/// - It handles a call without a transport.
/// - Each call is a `POST` to `/{name}/{call}`. (ex: `/services.Greeter/greet`)
/// - The request is the body, and so is the response.
/// - The `fmt` query parameter is the format when it is given. (ex: `?fmt=json`)
/// - Without it, the `Content-Type` of the request is the format, and without either it is binary.
/// - A path that isn't a call is `NotFound`, and another method of a call is `MethodNotAllowed`.
/// - A call is authorized next, so a call that isn't authorized has neither its format nor its request read.
/// - A format that isn't supported is `UnsupportedMediaType`.
/// - An error is its HTTP status, with its reason phrase and its message as the body.
/// - An exception of the authorizer or the call is `InternalServerError`, without its message.
template <typename Context, typename A>
    requires std::is_invocable_r_v<ServiceResult<Context>, const A&, std::string_view,
                                   std::string_view, const HttpRequest&>
HttpResponse handle_http(const Service<Context>& service, const A& authorizer,
                         const HttpRequest& request) {
    const std::optional<std::string_view> call = detail::path_call(service, request.path);
    if (!call) {
        return http_response(ServiceErrorReason::NotFound);
    }
    if (request.method != "POST") {
        return http_response(ServiceErrorReason::MethodNotAllowed);
    }
    try {
        const ServiceResult<Context> context = std::invoke(authorizer, service.name(), *call, request);
        if (!context) {
            return http_response(context.error());
        }
        const std::optional<Format> format = detail::call_format(request.query, request.content_type);
        if (!format) {
            return http_response(ServiceErrorReason::UnsupportedMediaType);
        }
        return detail::http_result(*format,
                                   service.handle(*context, *call, *format, request.body));
    } catch (...) {
        return http_response(ServiceErrorReason::InternalServerError);
    }
}

/// Handles the HTTP `request` of a call of the `service`, which has no context.
///
/// # Note
/// - It is the `handle_http` of an authorizer that authorizes every call.
inline HttpResponse handle_http(const Service<>& service, const HttpRequest& request) {
    const auto authorize_all = [](std::string_view, std::string_view, const HttpRequest&) {
        return std::monostate();
    };
    return handle_http(service, authorize_all, request);
}

} // namespace proto_packet
