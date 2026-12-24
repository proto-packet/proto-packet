#pragma once

#include <cstdint>
#include <string_view>
#include <utility>
#include <vector>

#include <proto_packet/detail/bytes.hpp>
#include <proto_packet/detail/deprecated.hpp>
#include <proto_packet/error.hpp>
#include <proto_packet/service/async_transport.hpp>
#include <proto_packet/service/client_error.hpp>
#include <proto_packet/service/client_result.hpp>
#include <proto_packet/service/format.hpp>
#include <proto_packet/service/payload.hpp>
#include <proto_packet/service/service_error.hpp>
#include <proto_packet/service/service_result.hpp>
#include <proto_packet/service/task.hpp>

PROTO_PACKET_ALLOW_DEPRECATED_BEGIN

namespace proto_packet {

/// Handles a call like `handle_call`, with a `call` of the `service` that is a coroutine.
///
/// # Note
/// - The `context`, the bytes of the `request` and the `service` outlive the task.
template <typename Q, typename R, typename S, typename Context>
Task<ServiceResult<std::vector<std::uint8_t>>>
handle_call_async(const Context& context, Format format, Bytes request, S& service,
                  Task<ServiceResult<typename R::Value>> (S::*call)(const Context&,
                                                                    typename Q::Value)) {
    ServiceResult<typename Q::Value> value = decode_request<Q>(format, request);
    if (!value) {
        co_return value.error();
    }
    // The task is a variable, since GCC 15 crashes on the request as a temporary of the `co_await`.
    Task<ServiceResult<typename R::Value>> task = (service.*call)(context, std::move(*value));
    const ServiceResult<typename R::Value> response = co_await std::move(task);
    if (!response) {
        co_return response.error();
    }
    co_return encode_response<R>(format, *response);
}

/// Handles a call that a service doesn't have, which is `NotFound`.
inline Task<ServiceResult<std::vector<std::uint8_t>>> unknown_call_async() {
    co_return ServiceErrorReason::NotFound;
}

} // namespace proto_packet

namespace proto_packet::detail {

/// Makes the `call` of the `service` with the encoded `request`, unless it couldn't be encoded.
template <typename R>
Task<ClientResult<typename R::Value>>
send_call_async(const AsyncTransport& transport, std::string_view service, std::string_view call,
                Format format, ClientResult<std::vector<std::uint8_t>> request) {
    if (!request) {
        co_return request.error();
    }
    const ClientResult<std::vector<std::uint8_t>> response =
        co_await transport.call(service, call, *request);
    if (!response) {
        co_return response.error();
    }
    co_return decode_response<R>(format, *response);
}

} // namespace proto_packet::detail

namespace proto_packet {

/// Makes a call like `make_call`, through a `transport` whose calls are coroutines.
///
/// # Note
/// - The `request` is encoded before the task is returned, so it doesn't outlive the task.
/// - The `transport`, the `service` and the `call` outlive the task.
template <typename Q, typename R>
Task<ClientResult<typename R::Value>>
make_call_async(const AsyncTransport& transport, std::string_view service, std::string_view call,
                const typename Q::Value& request) {
    const Format format = transport.format();
    ClientResult<std::vector<std::uint8_t>> bytes(std::in_place);
    if (const Error error = detail::encode_payload<Q>(format, request, *bytes);
        error != Error::None) {
        bytes = ClientError::invalid_request(error);
    }
    return detail::send_call_async<R>(transport, service, call, format, std::move(bytes));
}

} // namespace proto_packet

PROTO_PACKET_ALLOW_DEPRECATED_END
