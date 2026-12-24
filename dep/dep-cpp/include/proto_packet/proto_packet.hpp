#pragma once

// The headers of the standard library the generated code uses.
#include <array>
#include <compare>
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

#include <proto_packet/big_int.hpp>
#include <proto_packet/build.hpp>
#include <proto_packet/codec/collections.hpp>
#include <proto_packet/codec/edit.hpp>
#include <proto_packet/codec/forms.hpp>
#include <proto_packet/codec/numbers.hpp>
#include <proto_packet/codec/scalars.hpp>
#include <proto_packet/codec/support.hpp>
#include <proto_packet/codec/traits.hpp>
#include <proto_packet/detail/deprecated.hpp>
#include <proto_packet/error.hpp>
#include <proto_packet/fixed.hpp>
#include <proto_packet/floats.hpp>
#include <proto_packet/int128.hpp>
#include <proto_packet/json.hpp>
#include <proto_packet/order.hpp>
#include <proto_packet/probability.hpp>
#include <proto_packet/refs.hpp>
#include <proto_packet/result.hpp>
#include <proto_packet/types.hpp>
#include <proto_packet/views.hpp>

namespace proto_packet {

/// Encodes the `value` of a generated type to the `bytes`, which it replaces.
///
/// # Errors
/// - The `value` can't be encoded. (ex: a string that isn't UTF-8, or an enum of 0)
/// - The `value` is past a limit of the format. (ex: more than 64 levels)
template <typename T>
Error encode(const T& value, std::vector<std::uint8_t>& bytes) {
    return codec::encode_to<codec::Type<T>>(value, bytes);
}

/// Encodes the `value` of a generated type.
///
/// # Errors
/// - The `value` can't be encoded. (ex: a string that isn't UTF-8, or an enum of 0)
/// - The `value` is past a limit of the format. (ex: more than 64 levels)
template <typename T>
Result<std::vector<std::uint8_t>> encode(const T& value) {
    Result<std::vector<std::uint8_t>> result(std::in_place);
    result.fail(encode(value, *result));
    return result;
}

/// Gets the length of the encoded `value` of a generated type, without encoding it.
///
/// # Errors
/// - The `value` can't be encoded. (see [encode])
template <typename T>
Result<std::size_t> encoded_len(const T& value) {
    std::size_t len = 0;
    if (const Error error = codec::measure_value<codec::Type<T>>(value, len);
        error != Error::None) {
        return error;
    }
    return len;
}

/// Decodes the `bytes`, which are exactly an encoded value of a generated type, into the `value`.
///
/// # Errors
/// - The `bytes` aren't the one encoding of a value. (ex: a NaN that isn't the one NaN)
/// - The value nests more than 64 levels.
template <typename T>
Error decode(Bytes bytes, T& value) {
    return codec::read_value<codec::Type<T>>(bytes, value);
}

/// Decodes the `bytes`, which are exactly an encoded value of the generated type `T`.
///
/// # Errors
/// - The `bytes` aren't the one encoding of a value. (ex: a NaN that isn't the one NaN)
/// - The value nests more than 64 levels.
template <typename T>
Result<T> decode(Bytes bytes) {
    Result<T> result(std::in_place);
    result.fail(decode(bytes, *result));
    return result;
}

/// Writes the compact JSON of the `value` of a generated type to the `text`, which it replaces.
///
/// # Errors
/// - The `value` can't be written. (ex: a string that isn't UTF-8, or an enum of 0)
template <typename T>
Error to_json(const T& value, std::string& text) {
    return codec::write_json_to<codec::Type<T>>(value, text);
}

/// Gets the compact JSON text of the `value` of a generated type.
///
/// # Errors
/// - The `value` can't be written. (ex: a string that isn't UTF-8, or an enum of 0)
template <typename T>
Result<std::string> to_json(const T& value) {
    Result<std::string> result(std::in_place);
    result.fail(to_json(value, *result));
    return result;
}

/// Reads the JSON `text` of a value of a generated type into the `value`.
///
/// # Errors
/// - The `text` isn't JSON of a value of the type.
/// - The value nests more than 64 levels.
template <typename T>
Error from_json(std::string_view text, T& value) {
    return codec::read_json_from<codec::Type<T>>(text, value);
}

/// Reads the JSON `text` of a value of the generated type `T`.
///
/// # Errors
/// - The `text` isn't JSON of a value of the type.
/// - The value nests more than 64 levels.
template <typename T>
Result<T> from_json(std::string_view text) {
    Result<T> result(std::in_place);
    result.fail(from_json(text, *result));
    return result;
}

/// Calls `f(info, field)` for each field of the native struct or message `value`, in their order.
///
/// # Note
/// - The `info` is the [FieldInfo] of the field.
/// - The `field` is the member of the `value`, which is constant if the `value` is.
/// - A field of a message is a `std::optional`, which has no value when the field is absent.
/// - The fields that a message doesn't know are only in its `unknown_fields`.
template <typename T, typename F>
void for_each_field(T& value, F&& f) {
    codec::Type<std::remove_const_t<T>>::for_each_field(value, f);
}

/// Removes the field with the `tag` of the native `message`, known or not.
///
/// Returns `true` if there was one.
template <typename T>
    requires std::is_base_of_v<codec::MessageTraits, codec::Type<T>>
bool erase_field(T& message, std::uint16_t tag) {
    bool is_erased = message.unknown_fields.erase(tag);
    for_each_field(message, [&](const FieldInfo& info, auto& field) {
        if (info.tag == tag && field) {
            field.reset();
            is_erased = true;
        }
    });
    return is_erased;
}

} // namespace proto_packet
