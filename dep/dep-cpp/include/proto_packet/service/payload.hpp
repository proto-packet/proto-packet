#pragma once

#include <cstdint>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include <proto_packet/codec/support.hpp>
#include <proto_packet/codec/traits.hpp>
#include <proto_packet/error.hpp>
#include <proto_packet/service/format.hpp>
#include <proto_packet/service/service_error.hpp>
#include <proto_packet/service/service_result.hpp>

namespace proto_packet {

/// Decodes the `request` of a call in the `format`, as a value of the codec `C`.
///
/// # Errors
/// - `BadRequest`: the `request` isn't a value of the type, with the reason as the message.
template <typename C>
ServiceResult<typename C::Value> decode_request(Format format, Bytes request) {
    ServiceResult<typename C::Value> result(std::in_place);
    Error error = Error::None;
    if (format == Format::Json) {
        const std::string_view text(reinterpret_cast<const char*>(request.data()), request.size());
        error = codec::read_json_from<C>(text, *result);
    } else {
        error = codec::read_value<C>(request, *result);
    }
    if (error != Error::None) {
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
    Error error = Error::None;
    if (format == Format::Json) {
        std::string text;
        error = codec::write_json_to<C>(response, text);
        result->assign(text.begin(), text.end());
    } else {
        error = codec::encode_to<C>(response, *result);
    }
    if (error != Error::None) {
        return ServiceError(ServiceErrorReason::InternalServerError, std::string(message(error)));
    }
    return result;
}

/// Handles a call with the `context` & the `request` in the `format`, with the `call` of the `service`.
///
/// # Note
/// - The request is a value of the codec `Q`, & the response is a value of the codec `R`.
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

} // namespace proto_packet
