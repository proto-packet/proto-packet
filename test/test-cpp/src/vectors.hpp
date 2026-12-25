#pragma once

#include <cstdint>
#include <optional>
#include <span>
#include <string_view>
#include <utility>
#include <vector>

#include "forms.hpp"
#include "test.hpp"

namespace test {

/// A check of a vector of a type: its encoded bytes and its JSON.
using VectorCheck = void (*)(const std::vector<std::uint8_t>& bytes, std::string_view json);

/// A check of two vectors of a type: the encoded bytes of each.
using PairCheck = void (*)(const std::vector<std::uint8_t>& first,
                           const std::vector<std::uint8_t>& second);

/// A check of any bytes as the encoding of a type.
using BytesCheck = void (*)(const std::vector<std::uint8_t>& bytes);

/// A check of any text as the JSON of a type.
using JsonCheck = void (*)(std::string_view text);

/// A read of a text as the JSON of a type.
using JsonRead = std::optional<std::vector<std::uint8_t>> (*)(std::string_view text);

/// The checks of a type.
struct Checks {
    /// The check of each vector.
    VectorCheck vector = nullptr;

    /// The check of each two vectors. (see [check_pair])
    PairCheck pair = nullptr;

    /// The check of any bytes. (see [check_bytes])
    BytesCheck bytes = nullptr;

    /// The check of any text. (see [check_json])
    JsonCheck json = nullptr;

    /// The read of any text. (see [read_json])
    JsonRead read = nullptr;

    /// Checks if the bytes decode.
    bool (*decodes)(const std::vector<std::uint8_t>& bytes) = nullptr;

    /// Gets the error of writing the JSON of the bytes. (see [json_error])
    proto_packet::Error (*json_error)(const std::vector<std::uint8_t>& bytes) = nullptr;
};

/// The checks of a type, with its qualified schema name.
using NamedChecks = std::pair<std::string_view, Checks>;

// The checks of the structs, the messages and the variants, in files that compile in parallel.
// - The structs are in two files that take as long as each other.
std::span<const NamedChecks> struct_checks();
std::span<const NamedChecks> other_struct_checks();
std::span<const NamedChecks> message_checks();
std::span<const NamedChecks> variant_checks();

/// Gets the checks of the vectors of the type with the qualified schema `name`, or none.
const Checks* vector_checks(std::string_view name);

/// Checks that the values `a` and `b` of a `T` are in the order of their encoded bytes, if it is.
///
/// # Note
/// - A message and a variant are compared without writing them, in the order of their bytes.
template <typename T>
void check_order(const T& a, const T& b, const std::vector<std::uint8_t>& a_bytes,
                 const std::vector<std::uint8_t>& b_bytes) {
    if constexpr (proto_packet::codec::Type<T>::is_ordered_by_bytes) {
        CHECK((a <=> b) == (a_bytes <=> b_bytes));
    }
}

/// Checks if the `bytes` decode as a `T`.
template <typename T>
bool decodes(const std::vector<std::uint8_t>& bytes) {
    return proto_packet::decode<T>(bytes).has_value();
}

/// Gets the error of writing the JSON of the encoded `bytes` of a `T`.
template <typename T>
proto_packet::Error json_error(const std::vector<std::uint8_t>& bytes) {
    return proto_packet::to_json(decoded<T>(bytes)).error();
}

/// Checks that the `bytes` fail to decode as a `T`, or are the one encoding of their value.
///
/// # Note
/// - The forms of a `T` are made of the bytes iff they decode.
template <typename T>
proto_packet::Result<T> check_decode(const std::vector<std::uint8_t>& bytes) {
    proto_packet::Result<T> value = proto_packet::decode<T>(bytes);
    if (value) {
        CHECK_EQ(encoded(*value), bytes);
    }
    check_forms_accept<T>(bytes, value.has_value());
    return value;
}

/// Checks any `bytes` as the encoding of a `T`. (see [check_decode] and [check_forms])
template <typename T>
void check_bytes(const std::vector<std::uint8_t>& bytes) {
    if (check_decode<T>(bytes)) {
        check_forms<T>(bytes);
    }
}

/// Checks any `text` as the JSON of a `T`.
///
/// # Note
/// - A value that is read writes JSON that reads back to the same value.
/// - A value that is read and can be encoded decodes back to the same value.
template <typename T>
void check_json(std::string_view text) {
    const proto_packet::Result<T> value = proto_packet::from_json<T>(text);
    if (!value) {
        return;
    }
    const proto_packet::Result<std::string> json = proto_packet::to_json(*value);
    CHECK_OK(json);
    const proto_packet::Result<T> read = proto_packet::from_json<T>(*json);
    CHECK_OK(read);
    CHECK(*read == *value);
    CHECK_EQ(*proto_packet::to_json(*read), *json);
    const proto_packet::Result<std::vector<std::uint8_t>> bytes = proto_packet::encode(*value);
    if (bytes) {
        CHECK(decoded<T>(*bytes) == *value);
    }
}

/// Reads the JSON `text` of a `T`. Gets the encoded bytes of the value, or none if it isn't read.
template <typename T>
std::optional<std::vector<std::uint8_t>> read_json(std::string_view text) {
    const proto_packet::Result<T> value = proto_packet::from_json<T>(text);
    return value ? std::optional(encoded(*value)) : std::nullopt;
}

/// Checks that each change of the encoded `bytes` of a `T` fails to decode, or is one encoding.
///
/// # Note
/// - The changes are each flipped bit, each shorter prefix and an appended 0 byte.
/// - Changed bytes that decode are in the order of their bytes. (see [check_order])
template <typename T>
void check_one_encoding(const std::vector<std::uint8_t>& bytes) {
    const T original = *proto_packet::decode<T>(bytes);
    const auto check = [&](const std::vector<std::uint8_t>& changed) {
        if (const proto_packet::Result<T> value = check_decode<T>(changed)) {
            check_order(*value, original, changed, bytes);
        }
    };
    for (std::size_t i = 0; i < 8 * bytes.size(); ++i) {
        std::vector<std::uint8_t> changed = bytes;
        changed[i / 8] = static_cast<std::uint8_t>(changed[i / 8] ^ (1U << (i % 8)));
        check(changed);
    }
    for (std::size_t len = 0; len < bytes.size(); ++len) {
        check(std::vector<std::uint8_t>(bytes.begin(),
                                        bytes.begin() + static_cast<std::ptrdiff_t>(len)));
    }
    std::vector<std::uint8_t> longer = bytes;
    longer.push_back(0);
    check(longer);
}

/// Checks a vector of a `T`: its encoded `bytes` and its `json`.
///
/// # Note
/// - The bytes decode to a value with the JSON, which encodes to the bytes.
/// - The JSON reads to the same value, and it isn't read when it is cut short.
/// - The bytes are the one encoding of the value. (see [check_one_encoding])
/// - Every form of a `T` agrees with the value. (see [check_forms])
template <typename T>
void check_vector(const std::vector<std::uint8_t>& bytes, std::string_view json) {
    const proto_packet::Result<T> value = proto_packet::decode<T>(bytes);
    CHECK_OK(value);
    const proto_packet::Result<std::string> text = proto_packet::to_json(*value);
    CHECK_OK(text);
    CHECK_EQ(*text, std::string(json));
    CHECK_EQ(*proto_packet::encode(*value), bytes);
    const proto_packet::Result<T> read = proto_packet::from_json<T>(json);
    CHECK_OK(read);
    CHECK(*read == *value);
    CHECK_EQ(*proto_packet::encode(*read), bytes);
    check_cut_json<T>(json);
    check_one_encoding<T>(bytes);
    check_forms<T>(bytes);
}

/// Checks two vectors of a `T`: the setters of a buf of the `first` and the order of both.
template <typename T>
void check_pair(const std::vector<std::uint8_t>& first, const std::vector<std::uint8_t>& second) {
    check_setters<T>(first, second);
    check_order(*proto_packet::decode<T>(first), *proto_packet::decode<T>(second), first, second);
}

/// The checks of a `T`.
template <typename T>
inline constexpr Checks checks = {
    .vector = &check_vector<T>,
    .pair = &check_pair<T>,
    .bytes = &check_bytes<T>,
    .json = &check_json<T>,
    .read = &read_json<T>,
    .decodes = &decodes<T>,
    .json_error = &json_error<T>,
};

} // namespace test
