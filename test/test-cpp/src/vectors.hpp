#pragma once

#include <cstdint>
#include <span>
#include <string_view>
#include <utility>
#include <vector>

#include "forms.hpp"
#include "test.hpp"

namespace test {

/// A check of a vector of a type: its encoded bytes & its JSON.
using VectorCheck = void (*)(const std::vector<std::uint8_t>& bytes, std::string_view json);

/// A check of two vectors of a type: the encoded bytes of each.
using PairCheck = void (*)(const std::vector<std::uint8_t>& first,
                           const std::vector<std::uint8_t>& second);

/// The checks of the vectors of a type.
struct Checks {
    /// The check of each vector.
    VectorCheck vector = nullptr;

    /// The check of each two vectors. (see [check_setters])
    PairCheck pair = nullptr;
};

/// The checks of a type, with its qualified schema name.
using NamedChecks = std::pair<std::string_view, Checks>;

// The checks of the structs, the messages & the variants, in files that compile in parallel.
std::span<const NamedChecks> struct_checks();
std::span<const NamedChecks> message_checks();
std::span<const NamedChecks> variant_checks();

/// Gets the checks of the vectors of the type with the qualified schema `name`, or none.
const Checks* vector_checks(std::string_view name);

/// Checks that each change of the encoded `bytes` of a `T` fails to decode, or is one encoding.
///
/// # Note
/// - The changes are each flipped bit, each shorter prefix & an appended 0 byte.
/// - Changed bytes that decode encode back to exactly themselves.
/// - The forms of a `T` are made of the changed bytes iff they decode.
template <typename T>
void check_one_encoding(const std::vector<std::uint8_t>& bytes) {
    const auto check = [](const std::vector<std::uint8_t>& changed) {
        const proto_packet::Result<T> value = proto_packet::decode<T>(changed);
        if (value) {
            const proto_packet::Result<std::vector<std::uint8_t>> encoded =
                proto_packet::encode(*value);
            CHECK_OK(encoded);
            CHECK_EQ(*encoded, changed);
        }
        check_forms_accept<T>(changed, value.has_value());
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

/// Checks a vector of a `T`: its encoded `bytes` & its `json`.
///
/// # Note
/// - The bytes decode to a value with the JSON, which encodes to the bytes.
/// - The JSON reads to the same value.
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
    check_one_encoding<T>(bytes);
    check_forms<T>(bytes);
}

/// The checks of the vectors of a `T`.
template <typename T>
inline constexpr Checks checks = {.vector = &check_vector<T>, .pair = &check_setters<T>};

} // namespace test
