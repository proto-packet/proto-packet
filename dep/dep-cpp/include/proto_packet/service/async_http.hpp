#pragma once

#include <cstdint>
#include <functional>
#include <optional>
#include <string_view>
#include <type_traits>
#include <utility>
#include <variant>
#include <vector>

#include <proto_packet/service/async_service.hpp>
#include <proto_packet/service/format.hpp>
#include <proto_packet/service/http.hpp>
#include <proto_packet/service/service_error.hpp>
#include <proto_packet/service/service_result.hpp>
#include <proto_packet/service/task.hpp>

namespace proto_packet {

/// Handles the HTTP `request` of a call of the `service` like `handle_http`, without blocking.
///
/// # Note
/// - The `service` and what the `request` points to outlive the task, which holds the `authorizer`.
template <typename Context, typename A>
    requires std::is_invocable_r_v<ServiceResult<Context>, const A&, std::string_view,
                                   std::string_view, const HttpRequest&>
Task<HttpResponse> handle_http_async(const AsyncService<Context>& service, A authorizer,
                                     HttpRequest request) {
    const std::optional<std::string_view> call = detail::path_call(service, request.path);
    if (!call) {
        co_return http_response(ServiceErrorReason::NotFound);
    }
    if (request.method != "POST") {
        co_return http_response(ServiceErrorReason::MethodNotAllowed);
    }
    try {
        const ServiceResult<Context> context =
            std::invoke(std::as_const(authorizer), service.name(), *call, request);
        if (!context) {
            co_return http_response(context.error());
        }
        const std::optional<Format> format =
            detail::call_format(request.query, request.content_type);
        if (!format) {
            co_return http_response(ServiceErrorReason::UnsupportedMediaType);
        }
        co_return detail::http_result(
            *format, co_await service.handle(*context, *call, *format, request.body));
    } catch (...) {
        co_return http_response(ServiceErrorReason::InternalServerError);
    }
}

/// Handles the HTTP `request` of a call of the `service`, which has no context, without blocking.
///
/// # Note
/// - It is the `handle_http_async` of an authorizer that authorizes every call.
inline Task<HttpResponse> handle_http_async(const AsyncService<>& service, HttpRequest request) {
    const auto authorize_all = [](std::string_view, std::string_view, const HttpRequest&) {
        return std::monostate();
    };
    return handle_http_async(service, authorize_all, request);
}

} // namespace proto_packet
