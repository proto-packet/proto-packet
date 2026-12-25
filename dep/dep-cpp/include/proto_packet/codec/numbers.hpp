#pragma once

#include <algorithm>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <optional>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>

#include <proto_packet/big_int.hpp>
#include <proto_packet/codec/traits.hpp>
#include <proto_packet/fixed.hpp>
#include <proto_packet/floats.hpp>
#include <proto_packet/json.hpp>
#include <proto_packet/probability.hpp>
#include <proto_packet/types.hpp>

namespace proto_packet::codec {

/// Gets the number of the JSON `in` as an `f64`, if it is a number.
inline Error json_f64(JsonReader& in, double& value) noexcept {
    JsonNumber number;
    if (const Error error = in.number(number); error != Error::None) {
        return error;
    }
    if (number.kind == JsonNumber::Kind::Unsigned) {
        value = static_cast<double>(number.u);
    } else if (number.kind == JsonNumber::Kind::Signed) {
        value = static_cast<double>(number.i);
    } else {
        value = number.f;
    }
    return Error::None;
}

/// A float that is kept as its bits, `T`, which are little-endian.
///
/// # Note
/// - The bytes of -0.0 and of a NaN that isn't the one NaN fail, as they do for an `f32`.
template <typename T>
struct BitsFloatCodec : FixedTraits<sizeof(typename T::Bits)> {
    using Value = T;

    static Error measure(const Value&, std::size_t& len, int) noexcept {
        len += sizeof(typename T::Bits);
        return Error::None;
    }

    static std::uint8_t* write(const Value& value, std::uint8_t* out) noexcept {
        return detail::store(out, value.to_bits());
    }

    static Error read_fixed(const std::uint8_t* p, Value& value, int) noexcept {
        const std::optional<T> read = T::from_bits(detail::load<typename T::Bits>(p));
        if (!read) {
            return Error::InvalidFloat;
        }
        value = *read;
        return Error::None;
    }

    static Error read(Bytes bytes, Value& value, int levels) noexcept {
        return read_exact<BitsFloatCodec>(bytes, value, levels);
    }

    /// Reads the float with the `name`. (ex: `NaN`)
    static Error from_name(std::string_view name, Value& value) noexcept {
        if (name == "NaN") {
            value = T::nan();
        } else if (name == "Infinity") {
            value = T::infinity();
        } else if (name == "-Infinity") {
            value = T::neg_infinity();
        } else {
            return Error::InvalidJson;
        }
        return Error::None;
    }
};

/// An `f16`, which is a number in JSON, or the text of its name if it isn't finite.
///
/// # Note
/// - The number is the shortest `f64` that is read back as the float. (ex: `0.1`)
/// - A number is read as the nearest float, and a finite one past the largest float fails.
struct F16 : BitsFloatCodec<Float16> {
    static Error write_json(JsonWriter& out, const Value& value) {
        out.floating(value.to_shortest_f64());
        return Error::None;
    }

    static Error read_json(JsonReader& in, Value& value, int) {
        if (in.peek() == '"') {
            std::string text;
            if (const Error error = in.string(text); error != Error::None) {
                return error;
            }
            return from_name(text, value);
        }
        double number = 0;
        if (const Error error = json_f64(in, number); error != Error::None) {
            return error;
        }
        value = Float16::from_f64(number);
        return std::isfinite(number) && !value.is_finite() ? Error::InvalidJson : Error::None;
    }
};

/// An `f128`, which is the text of its shortest decimal in JSON, so no precision is lost.
///
/// # Note
/// - A number would be read as an `f64`, so it would lose precision and it isn't read.
struct F128 : BitsFloatCodec<Float128> {
    static Error write_json(JsonWriter& out, const Value& value) {
        out.string(value.to_text());
        return Error::None;
    }

    static Error read_json(JsonReader& in, Value& value, int) {
        std::string text;
        if (const Error error = in.string(text); error != Error::None) {
            return error;
        }
        const std::optional<Float128> read = Float128::from_text(text);
        if (!read) {
            return Error::InvalidJson;
        }
        value = *read;
        return Error::None;
    }
};

/// A `fixed<P, S>`, which is its scaled integer, and its text in JSON. (ex: `"12.50"`)
///
/// # Note
/// - A scaled integer of more than `P` digits fails.
/// - JSON text with fewer digits after the point is read, and so is an integer number.
template <std::uint32_t P, std::uint32_t S>
struct FixedCodec : FixedTraits<sizeof(typename Fixed<P, S>::Scaled)> {
    using Value = Fixed<P, S>;

    /// The bits of the scaled integer.
    using Bits = std::conditional_t<(P <= 18), std::uint64_t, u128>;

    static constexpr bool is_text_key = true;

    static Error measure(const Value&, std::size_t& len, int) noexcept {
        len += sizeof(Bits);
        return Error::None;
    }

    static std::uint8_t* write(const Value& value, std::uint8_t* out) noexcept {
        return detail::store(out, static_cast<Bits>(value.scaled()));
    }

    static Error read_fixed(const std::uint8_t* p, Value& value, int) noexcept {
        using Scaled = Value::Scaled;
        const std::optional<Value> read =
            Value::from_scaled(static_cast<Scaled>(detail::load<Bits>(p)));
        if (!read) {
            return Error::InvalidFixed;
        }
        value = *read;
        return Error::None;
    }

    static Error read(Bytes bytes, Value& value, int levels) noexcept {
        return read_exact<FixedCodec>(bytes, value, levels);
    }

    static Error write_json(JsonWriter& out, const Value& value) {
        return write_key(out, value);
    }

    static Error read_json(JsonReader& in, Value& value, int) {
        std::string text;
        if (in.peek() == '"') {
            if (const Error error = in.string(text); error != Error::None) {
                return error;
            }
            return read_key(text, value);
        }
        JsonNumber number;
        if (const Error error = in.number(number); error != Error::None) {
            return error;
        }
        if (number.kind == JsonNumber::Kind::Unsigned) {
            detail::write_integer(text, number.u);
        } else if (number.kind == JsonNumber::Kind::Signed) {
            detail::write_integer(text, number.i);
        } else {
            return Error::InvalidJson;
        }
        return read_key(text, value);
    }

    static Error write_key(JsonWriter& out, const Value& value) {
        out.string(value.to_text());
        return Error::None;
    }

    static Error read_key(std::string_view text, Value& value) {
        const std::optional<Value> read = Value::from_text(text);
        if (!read) {
            return Error::InvalidJson;
        }
        value = *read;
        return Error::None;
    }
};

/// A probability of the bits `B`, which are little-endian, and a number from 0 to 1 in JSON.
///
/// # Note
/// - The number is the nearest `f64`, which is read back as the same probability.
/// - A number is read as the nearest probability, and one that isn't from 0 to 1 fails.
template <typename B>
struct ProbabilityCodec : FixedTraits<sizeof(B)> {
    using Value = Probability<B>;

    static Error measure(const Value&, std::size_t& len, int) noexcept {
        len += sizeof(B);
        return Error::None;
    }

    static std::uint8_t* write(const Value& value, std::uint8_t* out) noexcept {
        return detail::store(out, value.to_bits());
    }

    static Error read_fixed(const std::uint8_t* p, Value& value, int) noexcept {
        value = Value::from_bits(detail::load<B>(p));
        return Error::None;
    }

    static Error read(Bytes bytes, Value& value, int levels) noexcept {
        return read_exact<ProbabilityCodec>(bytes, value, levels);
    }

    static Error write_json(JsonWriter& out, const Value& value) {
        out.floating(value.to_f64());
        return Error::None;
    }

    static Error read_json(JsonReader& in, Value& value, int) {
        double number = 0;
        if (const Error error = json_f64(in, number); error != Error::None) {
            return error;
        }
        if (number < 0 || number > 1) {
            return Error::InvalidJson;
        }
        value = Value::from_f64(number);
        return Error::None;
    }
};

using P8 = ProbabilityCodec<std::uint8_t>;
using P16 = ProbabilityCodec<std::uint16_t>;
using P32 = ProbabilityCodec<std::uint32_t>;

/// A `bigint`, which is its fewest two's complement bytes, and its decimal text in JSON.
///
/// # Note
/// - It is variable-size, and 0 has no bytes.
/// - An integer number is read from JSON too.
/// - A value of more than 4,300 digits has no JSON.
struct BigIntCodec : Traits {
    using Value = BigInt;

    /// The most digits of a value in JSON.
    ///
    /// # Note
    /// - A longer one takes so long to convert that it blocks a server.
    static constexpr std::size_t max_digits = 4300;

    /// The most bytes of a value of `max_digits` digits.
    static constexpr std::size_t max_digits_size = 1786;

    static constexpr bool is_text_key = true;

    static Error measure(const Value& value, std::size_t& len, int) noexcept {
        len += value.bytes().size();
        return Error::None;
    }

    static std::uint8_t* write(const Value& value, std::uint8_t* out) noexcept {
        const Bytes bytes = value.bytes();
        if (!bytes.empty()) {
            std::memcpy(out, bytes.data(), bytes.size());
        }
        return out + bytes.size();
    }

    static Error read(Bytes bytes, Value& value, int) {
        if (const Error error = BigIntRef::validate(bytes); error != Error::None) {
            return error;
        }
        value = BigInt(detail::trusted, std::vector<std::uint8_t>(bytes.begin(), bytes.end()));
        return Error::None;
    }

    static Error write_json(JsonWriter& out, const Value& value) {
        return write_key(out, value);
    }

    static Error read_json(JsonReader& in, Value& value, int) {
        if (in.peek() == '"') {
            std::string text;
            if (const Error error = in.string(text); error != Error::None) {
                return error;
            }
            return read_key(text, value);
        }
        JsonNumber number;
        if (const Error error = in.number(number); error != Error::None) {
            return error;
        }
        if (number.kind == JsonNumber::Kind::Unsigned) {
            value = BigInt(number.u);
        } else if (number.kind == JsonNumber::Kind::Signed) {
            value = BigInt(number.i);
        } else {
            return Error::InvalidJson;
        }
        return Error::None;
    }

    static Error write_key(JsonWriter& out, const Value& value) {
        if (value.bytes().size() > max_digits_size) {
            return Error::TooLarge;
        }
        const std::string text = value.to_text();
        if (text.size() - (value.is_negative() ? 1 : 0) > max_digits) {
            return Error::TooLarge;
        }
        out.string(text);
        return Error::None;
    }

    static Error read_key(std::string_view text, Value& value) {
        const std::size_t start = (std::min)(text.find_first_not_of("-0"), text.size());
        if (text.size() - start > max_digits) {
            return Error::InvalidJson;
        }
        std::optional<BigInt> read = BigInt::from_text(text);
        if (!read) {
            return Error::InvalidJson;
        }
        value = std::move(*read);
        return Error::None;
    }
};

} // namespace proto_packet::codec
