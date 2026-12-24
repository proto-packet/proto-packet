#pragma once

#include <cstdint>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include <proto_packet/codec/support.hpp>
#include <proto_packet/codec/traits.hpp>
#include <proto_packet/detail/deprecated.hpp>
#include <proto_packet/error.hpp>
#include <proto_packet/service/client_error.hpp>
#include <proto_packet/service/client_result.hpp>
#include <proto_packet/service/format.hpp>
#include <proto_packet/service/service_error.hpp>
#include <proto_packet/service/service_result.hpp>
#include <proto_packet/service/transport.hpp>

PROTO_PACKET_ALLOW_DEPRECATED_BEGIN

namespace proto_packet::detail {

/// Encodes the `value` of the codec `C` in the `format` to the `payload`, which it replaces.
template <typename C>
Error encode_payload(Format format, const typename C::Value& value,
                     std::vector<std::uint8_t>& payload) {
    if (format == Format::Json) {
        std::string text;
        const Error error = codec::write_json_to<C>(value, text);
        payload.assign(text.begin(), text.end());
        return error;
    }
    return codec::encode_to<C>(value, payload);
}

/// Decodes the `payload` in the `format` into the `value` of the codec `C`.
template <typename C>
Error decode_payload(Format format, Bytes payload, typename C::Value& value) {
    if (format == Format::Json) {
        const std::string_view text(reinterpret_cast<const char*>(payload.data()), payload.size());
        return codec::read_json_from<C>(text, value);
    }
    return codec::read_value<C>(payload, value);
}

/// Decodes the `response` a client got in the `format`, as a value of the codec `C`.
template <typename C>
ClientResult<typename C::Value> decode_response(Format format, Bytes response) {
    ClientResult<typename C::Value> result(std::in_place);
    if (const Error error = decode_payload<C>(format, response, *result); error != Error::None) {
        return ClientError::invalid_response(error);
    }
    return result;
}

} // namespace proto_packet::detail

namespace proto_packet {

/// Decodes the `request` of a call in the `format`, as a value of the codec `C`.
///
/// # Errors
/// - `BadRequest`: the `request` isn't a value of the type, with the reason as the message.
template <typename C>
ServiceResult<typename C::Value> decode_request(Format format, Bytes request) {
    ServiceResult<typename C::Value> result(std::in_place);
    if (const Error error = detail::decode_payload<C>(format, request, *result);
        error != Error::None) {
        return ServiceError(ServiceErrorReason::BadRequest, std::string(message(error)));
    }
    return result;
}

/// Encodes the `response` of a call in the `format`, as a value of the codec `C`.
///
/// # Errors
/// - `InternalServerError`: the `response` can't be encoded, with the reason as the message.
template <typename C>
ServiceResult<std::vector<std::uint8_t>> encode_response(Format format,
                                                         const typename C::Value& response) {
    ServiceResult<std::vector<std::uint8_t>> result(std::in_place);
    if (const Error error = detail::encode_payload<C>(format, response, *result);
        error != Error::None) {
        return ServiceErrorReason::InternalServerError;
    }
    return result;
}

/// Handles a call with the `context` and the `request` in the `format`, with the `call` of the
/// `service`.
///
/// # Note
/// - The request is a value of the codec `Q`, and the response is a value of the codec `R`.
///
/// # Errors
/// - `BadRequest`: the `request` isn't a value of its type.
/// - The error of the call.
/// - `InternalServerError`: the response can't be encoded.
template <typename Q, typename R, typename S, typename Context>
ServiceResult<std::vector<std::uint8_t>>
handle_call(const Context& context, Format format, Bytes request, S& service,
            ServiceResult<typename R::Value> (S::*call)(const Context&, typename Q::Value)) {
    ServiceResult<typename Q::Value> value = decode_request<Q>(format, request);
    if (!value) {
        return value.error();
    }
    const ServiceResult<typename R::Value> response = (service.*call)(context, std::move(*value));
    if (!response) {
        return response.error();
    }
    return encode_response<R>(format, *response);
}

/// Makes the `call` of the `service` with the `request` through the `transport`. Gets the response.
///
/// # Note
/// - The request is a value of the codec `Q`, and the response is a value of the codec `R`.
/// - The request and the response are in the format of the `transport`.
///
/// # Errors
/// - `InvalidRequest`: the `request` can't be encoded.
/// - The error of the `transport`.
/// - `InvalidResponse`: the response isn't a value of its type.
template <typename Q, typename R>
ClientResult<typename R::Value> make_call(const Transport& transport, std::string_view service,
                                          std::string_view call,
                                          const typename Q::Value& request) {
    const Format format = transport.format();
    std::vector<std::uint8_t> bytes;
    if (const Error error = detail::encode_payload<Q>(format, request, bytes);
        error != Error::None) {
        return ClientError::invalid_request(error);
    }
    const ClientResult<std::vector<std::uint8_t>> response = transport.call(service, call, bytes);
    if (!response) {
        return response.error();
    }
    return detail::decode_response<R>(format, *response);
}

} // namespace proto_packet

PROTO_PACKET_ALLOW_DEPRECATED_END
