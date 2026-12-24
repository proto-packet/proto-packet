#pragma once

#include <chrono>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <limits>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>

#include <proto_packet/codec/traits.hpp>
#include <proto_packet/detail/text.hpp>
#include <proto_packet/types.hpp>

namespace proto_packet::codec {

/// A `bool`, which is a byte of 0 or 1 alone, and a bit in a struct, an array, a list or a map.
struct Bool : FixedTraits<1> {
    using Value = bool;

    static constexpr bool is_bool = true;

    static Error measure(const Value&, std::size_t& len, int) noexcept {
        len += size;
        return Error::None;
    }

    static std::uint8_t* write(const Value& value, std::uint8_t* out) noexcept {
        *out = value ? 1 : 0;
        return out + 1;
    }

    static Error read_fixed(const std::uint8_t* p, Value& value, int) noexcept {
        if (*p > 1) {
            return Error::InvalidBool;
        }
        value = *p == 1;
        return Error::None;
    }

    static Error read(Bytes bytes, Value& value, int levels) noexcept {
        return read_exact<Bool>(bytes, value, levels);
    }

    static Error write_json(JsonWriter& out, const Value& value) {
        out.raw(value ? "true" : "false");
        return Error::None;
    }

    static Error read_json(JsonReader& in, Value& value, int) {
        return in.boolean(value);
    }
};

/// Reads the JSON `number` of an integer of the type `T`.
template <typename T>
Error integer_of(const JsonNumber& number, T& value) noexcept {
    if (number.kind == JsonNumber::Kind::Unsigned) {
        if (number.u > static_cast<std::uint64_t>((std::numeric_limits<T>::max)())) {
            return Error::InvalidJson;
        }
        value = static_cast<T>(number.u);
        return Error::None;
    }
    if (number.kind == JsonNumber::Kind::Signed) {
        if (!std::is_signed_v<T> ||
            number.i < static_cast<std::int64_t>((std::numeric_limits<T>::min)())) {
            return Error::InvalidJson;
        }
        value = static_cast<T>(number.i);
        return Error::None;
    }
    return Error::InvalidJson;
}

/// Reads the text of an integer of the type `T`, as Rust's `str::parse` does.
template <typename T>
Error integer_text(std::string_view text, T& value) noexcept {
    if constexpr (std::is_signed_v<T>) {
        i128 parsed = 0;
        const auto max = static_cast<u128>((std::numeric_limits<T>::max)());
        if (!detail::parse_signed(text, max, parsed)) {
            return Error::InvalidJson;
        }
        value = static_cast<T>(parsed);
    } else {
        u128 parsed = 0;
        const auto max = static_cast<u128>((std::numeric_limits<T>::max)());
        if (!detail::parse_unsigned(text, max, parsed)) {
            return Error::InvalidJson;
        }
        value = static_cast<T>(parsed);
    }
    return Error::None;
}

/// An integer of up to 64 bits, which is two's complement and little-endian.
///
/// # Note
/// - A JSON integer of more than 32 bits is text, which a reader also takes as a number.
template <typename T>
struct Integer : FixedTraits<sizeof(T)> {
    using Value = T;
    using Bits = std::make_unsigned_t<T>;

    static constexpr bool is_byte = std::is_same_v<T, std::uint8_t>;
    static constexpr bool is_text_key = true;
    static constexpr bool is_quoted = sizeof(T) > 4;

    static Error measure(const Value&, std::size_t& len, int) noexcept {
        len += sizeof(T);
        return Error::None;
    }

    static std::uint8_t* write(const Value& value, std::uint8_t* out) noexcept {
        return detail::store(out, static_cast<Bits>(value));
    }

    static Error read_fixed(const std::uint8_t* p, Value& value, int) noexcept {
        value = static_cast<T>(detail::load<Bits>(p));
        return Error::None;
    }

    static Error read(Bytes bytes, Value& value, int levels) noexcept {
        return read_exact<Integer>(bytes, value, levels);
    }

    static Error write_json(JsonWriter& out, const Value& value) {
        if constexpr (is_quoted) {
            out.quoted(value);
        } else {
            out.number(value);
        }
        return Error::None;
    }

    static Error read_json(JsonReader& in, Value& value, int) {
        if (is_quoted && in.peek() == '"') {
            std::string text;
            if (const Error error = in.string(text); error != Error::None) {
                return error;
            }
            return integer_text(text, value);
        }
        JsonNumber number;
        if (const Error error = in.number(number); error != Error::None) {
            return error;
        }
        return integer_of(number, value);
    }

    static Error write_key(JsonWriter& out, const Value& value) {
        out.quoted(value);
        return Error::None;
    }

    static Error read_key(std::string_view text, Value& value) {
        if constexpr (is_quoted) {
            return integer_text(text, value);
        } else {
            JsonNumber number;
            if (const Error error = JsonReader::number_text(text, number); error != Error::None) {
                return error;
            }
            return integer_of(number, value);
        }
    }
};

using U8 = Integer<std::uint8_t>;
using U16 = Integer<std::uint16_t>;
using U32 = Integer<std::uint32_t>;
using U64 = Integer<std::uint64_t>;
using I8 = Integer<std::int8_t>;
using I16 = Integer<std::int16_t>;
using I32 = Integer<std::int32_t>;
using I64 = Integer<std::int64_t>;

/// Reads the JSON text or number of a 128-bit integer, with the `parse` of its text.
template <typename T, typename P>
Error read_json_128(JsonReader& in, T& value, P parse) {
    if (in.peek() == '"') {
        std::string text;
        if (const Error error = in.string(text); error != Error::None) {
            return error;
        }
        return parse(text, value) ? Error::None : Error::InvalidJson;
    }
    JsonNumber number;
    if (const Error error = in.number(number); error != Error::None) {
        return error;
    }
    if (number.kind == JsonNumber::Kind::Unsigned) {
        value = static_cast<T>(number.u);
        return Error::None;
    }
    if (number.kind == JsonNumber::Kind::Signed && static_cast<T>(-1) < 0) {
        value = static_cast<T>(number.i);
        return Error::None;
    }
    return Error::InvalidJson;
}

/// A `u128`, which is little-endian, and text in JSON.
struct U128 : FixedTraits<16> {
    using Value = u128;

    static constexpr bool is_text_key = true;

    static Error measure(const Value&, std::size_t& len, int) noexcept {
        len += size;
        return Error::None;
    }

    static std::uint8_t* write(const Value& value, std::uint8_t* out) noexcept {
        return detail::store(out, value);
    }

    static Error read_fixed(const std::uint8_t* p, Value& value, int) noexcept {
        value = detail::load<u128>(p);
        return Error::None;
    }

    static Error read(Bytes bytes, Value& value, int levels) noexcept {
        return read_exact<U128>(bytes, value, levels);
    }

    static Error write_json(JsonWriter& out, const Value& value) {
        out.quoted(value);
        return Error::None;
    }

    static Error read_json(JsonReader& in, Value& value, int) {
        return read_json_128(in, value, parse);
    }

    static Error write_key(JsonWriter& out, const Value& value) {
        out.quoted(value);
        return Error::None;
    }

    static Error read_key(std::string_view text, Value& value) {
        return parse(text, value) ? Error::None : Error::InvalidJson;
    }

    /// Parses the `text` of a `u128`.
    static bool parse(std::string_view text, Value& value) {
        return detail::parse_unsigned(text, ~static_cast<u128>(0), value);
    }
};

/// An `i128`, which is two's complement and little-endian, and text in JSON.
struct I128 : FixedTraits<16> {
    using Value = i128;

    static constexpr bool is_text_key = true;

    static Error measure(const Value&, std::size_t& len, int) noexcept {
        len += size;
        return Error::None;
    }

    static std::uint8_t* write(const Value& value, std::uint8_t* out) noexcept {
        return detail::store(out, static_cast<u128>(value));
    }

    static Error read_fixed(const std::uint8_t* p, Value& value, int) noexcept {
        value = static_cast<i128>(detail::load<u128>(p));
        return Error::None;
    }

    static Error read(Bytes bytes, Value& value, int levels) noexcept {
        return read_exact<I128>(bytes, value, levels);
    }

    static Error write_json(JsonWriter& out, const Value& value) {
        out.quoted(value);
        return Error::None;
    }

    static Error read_json(JsonReader& in, Value& value, int) {
        return read_json_128(in, value, parse);
    }

    static Error write_key(JsonWriter& out, const Value& value) {
        out.quoted(value);
        return Error::None;
    }

    static Error read_key(std::string_view text, Value& value) {
        return parse(text, value) ? Error::None : Error::InvalidJson;
    }

    /// Parses the `text` of an `i128`.
    static bool parse(std::string_view text, Value& value) {
        return detail::parse_signed(text, ~static_cast<u128>(0) >> 1, value);
    }
};

/// A float, which is IEEE 754 and little-endian, with only one NaN and no -0.0.
///
/// # Note
/// - A value is written with the one NaN for any NaN, and 0.0 for -0.0.
template <typename F, typename B>
struct Float : FixedTraits<sizeof(F)> {
    using Value = F;

    static_assert(std::numeric_limits<F>::is_iec559 && sizeof(F) == sizeof(B));

    /// The bits of the one NaN.
    static constexpr B nan_bits = sizeof(F) == 4 ? 0x7FC00000U : 0x7FF8000000000000U;

    /// The bits of -0.0.
    static constexpr B negative_zero_bits = static_cast<B>(1) << (8 * sizeof(B) - 1);

    static Error measure(const Value&, std::size_t& len, int) noexcept {
        len += sizeof(F);
        return Error::None;
    }

    static std::uint8_t* write(const Value& value, std::uint8_t* out) noexcept {
        B bits = 0;
        if (std::isnan(value)) {
            bits = nan_bits;
        } else if (value != 0) {
            std::memcpy(&bits, &value, sizeof(F));
        }
        return detail::store(out, bits);
    }

    static Error read_fixed(const std::uint8_t* p, Value& value, int) noexcept {
        const B bits = detail::load<B>(p);
        std::memcpy(&value, &bits, sizeof(F));
        if ((std::isnan(value) && bits != nan_bits) || bits == negative_zero_bits) {
            return Error::InvalidFloat;
        }
        return Error::None;
    }

    static Error read(Bytes bytes, Value& value, int levels) noexcept {
        return read_exact<Float>(bytes, value, levels);
    }

    static Error write_json(JsonWriter& out, const Value& value) {
        out.floating(value);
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
        JsonNumber number;
        if (const Error error = in.number(number); error != Error::None) {
            return error;
        }
        if (number.kind == JsonNumber::Kind::Unsigned) {
            value = static_cast<F>(number.u);
        } else if (number.kind == JsonNumber::Kind::Signed) {
            value = static_cast<F>(number.i);
        } else {
            return narrow(number.f, value);
        }
        return Error::None;
    }

    /// Sets the `value` to the `f64`, rounded to the float. Fails if it is too large for it.
    static Error narrow(double f, Value& value) noexcept {
        if constexpr (sizeof(F) == 4) {
            if (std::abs(f) >= 0x1.ffffffp+127) {
                return Error::InvalidJson;
            }
            if (std::abs(f) > static_cast<double>((std::numeric_limits<float>::max)())) {
                const float max = (std::numeric_limits<float>::max)();
                value = f < 0 ? -max : max;
                return Error::None;
            }
        }
        value = static_cast<F>(f);
        if (value == 0) {
            value = 0;
        }
        return Error::None;
    }

    /// Reads the float with the `name`. (ex: `NaN`)
    static Error from_name(std::string_view name, Value& value) noexcept {
        if (name == "NaN") {
            value = std::numeric_limits<F>::quiet_NaN();
        } else if (name == "Infinity") {
            value = std::numeric_limits<F>::infinity();
        } else if (name == "-Infinity") {
            value = -std::numeric_limits<F>::infinity();
        } else {
            return Error::InvalidJson;
        }
        return Error::None;
    }
};

using F32 = Float<float, std::uint32_t>;
using F64 = Float<double, std::uint64_t>;

/// Gets the char of the `text`, which is exactly one char of well-formed UTF-8.
inline Error char_of(std::string_view text, char32_t& value) noexcept {
    if (text.empty()) {
        return Error::InvalidJson;
    }
    const auto first = static_cast<unsigned char>(text[0]);
    const std::size_t len = first < 0x80 ? 1 : first < 0xE0 ? 2
                                           : first < 0xF0   ? 3
                                                            : 4;
    if (text.size() != len) {
        return Error::InvalidJson;
    }
    char32_t c = len == 1 ? char32_t{first} : static_cast<char32_t>(first & (0x7FU >> len));
    for (std::size_t i = 1; i < len; ++i) {
        c = c << 6 | (static_cast<unsigned char>(text[i]) & 0x3FU);
    }
    value = c;
    return Error::None;
}

/// Writes the UTF-8 of the `value`, which is a Unicode scalar value.
inline void write_char(std::string& out, char32_t value) {
    if (value < 0x80) {
        out += static_cast<char>(value);
    } else if (value < 0x800) {
        out += static_cast<char>(0xC0 | value >> 6);
        out += static_cast<char>(0x80 | (value & 0x3F));
    } else if (value < 0x10000) {
        out += static_cast<char>(0xE0 | value >> 12);
        out += static_cast<char>(0x80 | (value >> 6 & 0x3F));
        out += static_cast<char>(0x80 | (value & 0x3F));
    } else {
        out += static_cast<char>(0xF0 | value >> 18);
        out += static_cast<char>(0x80 | (value >> 12 & 0x3F));
        out += static_cast<char>(0x80 | (value >> 6 & 0x3F));
        out += static_cast<char>(0x80 | (value & 0x3F));
    }
}

/// A `char`, which is the `u32` of a Unicode scalar value.
struct Char : FixedTraits<4> {
    using Value = char32_t;

    static constexpr bool is_text_key = true;

    static Error measure(const Value& value, std::size_t& len, int) noexcept {
        len += size;
        return detail::is_char(value) ? Error::None : Error::InvalidChar;
    }

    static std::uint8_t* write(const Value& value, std::uint8_t* out) noexcept {
        return detail::store(out, static_cast<std::uint32_t>(value));
    }

    static Error read_fixed(const std::uint8_t* p, Value& value, int) noexcept {
        value = static_cast<char32_t>(detail::load_u32(p));
        return detail::is_char(value) ? Error::None : Error::InvalidChar;
    }

    static Error read(Bytes bytes, Value& value, int levels) noexcept {
        return read_exact<Char>(bytes, value, levels);
    }

    static Error write_json(JsonWriter& out, const Value& value) {
        return write_key(out, value);
    }

    static Error read_json(JsonReader& in, Value& value, int) {
        std::string text;
        if (const Error error = in.string(text); error != Error::None) {
            return error;
        }
        return char_of(text, value);
    }

    static Error write_key(JsonWriter& out, const Value& value) {
        if (!detail::is_char(value)) {
            return Error::InvalidChar;
        }
        std::string text;
        write_char(text, value);
        out.string(text);
        return Error::None;
    }

    static Error read_key(std::string_view text, Value& value) {
        return char_of(text, value);
    }
};

/// A `uuid`, which is its 16 bytes as they are.
struct UuidCodec : FixedTraits<16> {
    using Value = Uuid;

    static constexpr bool is_text_key = true;

    static Error measure(const Value&, std::size_t& len, int) noexcept {
        len += size;
        return Error::None;
    }

    static std::uint8_t* write(const Value& value, std::uint8_t* out) noexcept {
        std::memcpy(out, value.bytes.data(), size);
        return out + size;
    }

    static Error read_fixed(const std::uint8_t* p, Value& value, int) noexcept {
        std::memcpy(value.bytes.data(), p, size);
        return Error::None;
    }

    static Error read(Bytes bytes, Value& value, int levels) noexcept {
        return read_exact<UuidCodec>(bytes, value, levels);
    }

    static Error write_json(JsonWriter& out, const Value& value) {
        return write_key(out, value);
    }

    static Error read_json(JsonReader& in, Value& value, int) {
        std::string text;
        if (const Error error = in.string(text); error != Error::None) {
            return error;
        }
        return read_key(text, value);
    }

    static Error write_key(JsonWriter& out, const Value& value) {
        std::string text;
        detail::write_uuid(text, value);
        out.string(text);
        return Error::None;
    }

    static Error read_key(std::string_view text, Value& value) {
        return detail::read_uuid(text, value) ? Error::None : Error::InvalidText;
    }
};

/// A `string`, which is well-formed UTF-8.
struct String : Traits {
    using Value = std::string;

    static constexpr bool is_text_key = true;

    static Error measure(const Value& value, std::size_t& len, int) noexcept {
        len += value.size();
        return detail::is_utf8(value) ? Error::None : Error::InvalidUtf8;
    }

    static std::uint8_t* write(const Value& value, std::uint8_t* out) noexcept {
        if (!value.empty()) {
            std::memcpy(out, value.data(), value.size());
        }
        return out + value.size();
    }

    static Error read(Bytes bytes, Value& value, int) {
        if (!detail::is_utf8(bytes.data(), bytes.size())) {
            return Error::InvalidUtf8;
        }
        value.assign(reinterpret_cast<const char*>(bytes.data()), bytes.size());
        return Error::None;
    }

    static Error write_json(JsonWriter& out, const Value& value) {
        return write_key(out, value);
    }

    static Error read_json(JsonReader& in, Value& value, int) {
        return in.string(value);
    }

    static Error write_key(JsonWriter& out, const Value& value) {
        if (!detail::is_utf8(value)) {
            return Error::InvalidUtf8;
        }
        out.string(value);
        return Error::None;
    }

    static Error read_key(std::string_view text, Value& value) {
        value.assign(text);
        return Error::None;
    }
};

/// A `date`, which is an `i32` of days since 1970-01-01, and its ISO 8601 date in JSON.
struct DateCodec : FixedTraits<4> {
    using Value = Date;

    static constexpr bool is_text_key = true;

    /// Checks if the `value` is in the range of an `i32` of days.
    static bool is_valid(const Value& value) noexcept {
        if constexpr (sizeof(Value::rep) > 4) {
            const auto days = value.time_since_epoch().count();
            return days >= INT32_MIN && days <= INT32_MAX;
        } else {
            return true;
        }
    }

    static Error measure(const Value& value, std::size_t& len, int) noexcept {
        len += size;
        return is_valid(value) ? Error::None : Error::InvalidDate;
    }

    static std::uint8_t* write(const Value& value, std::uint8_t* out) noexcept {
        const auto days = static_cast<std::int32_t>(value.time_since_epoch().count());
        return detail::store(out, static_cast<std::uint32_t>(days));
    }

    static Error read_fixed(const std::uint8_t* p, Value& value, int) noexcept {
        value = Value(std::chrono::days(static_cast<std::int32_t>(detail::load_u32(p))));
        return Error::None;
    }

    static Error read(Bytes bytes, Value& value, int levels) noexcept {
        return read_exact<DateCodec>(bytes, value, levels);
    }

    static Error write_json(JsonWriter& out, const Value& value) {
        return write_key(out, value);
    }

    static Error read_json(JsonReader& in, Value& value, int) {
        std::string text;
        if (const Error error = in.string(text); error != Error::None) {
            return error;
        }
        return read_key(text, value);
    }

    static Error write_key(JsonWriter& out, const Value& value) {
        if (!is_valid(value)) {
            return Error::InvalidDate;
        }
        std::string text;
        detail::write_date(text, static_cast<std::int32_t>(value.time_since_epoch().count()));
        out.string(text);
        return Error::None;
    }

    static Error read_key(std::string_view text, Value& value) {
        std::int32_t days = 0;
        if (!detail::read_date(text, days)) {
            return Error::InvalidText;
        }
        value = Value(std::chrono::days(days));
        return Error::None;
    }
};

/// A time that is an `i64` count of its unit, `T`, which is text in JSON.
///
/// # Note
/// - The `T` is a `std::chrono` time point or duration.
template <typename T>
struct Ticks : FixedTraits<8> {
    using Value = T;

    static constexpr bool is_text_key = true;

    /// Checks if the type is a duration, not a time point.
    static constexpr bool is_duration = std::is_same_v<T, Duration>;

    /// Gets the count of the `value`.
    static std::int64_t count(const Value& value) noexcept {
        if constexpr (is_duration) {
            return static_cast<std::int64_t>(value.count());
        } else {
            return static_cast<std::int64_t>(value.time_since_epoch().count());
        }
    }

    /// Creates the value of the `ticks`.
    static Value of(std::int64_t ticks) noexcept {
        if constexpr (is_duration) {
            return Value(static_cast<Value::rep>(ticks));
        } else {
            return Value(typename Value::duration(ticks));
        }
    }

    static Error measure(const Value&, std::size_t& len, int) noexcept {
        len += size;
        return Error::None;
    }

    static std::uint8_t* write(const Value& value, std::uint8_t* out) noexcept {
        return detail::store(out, static_cast<std::uint64_t>(count(value)));
    }

    static Error read_fixed(const std::uint8_t* p, Value& value, int) noexcept {
        value = of(static_cast<std::int64_t>(detail::load_u64(p)));
        return Error::None;
    }

    static Error read(Bytes bytes, Value& value, int levels) noexcept {
        return read_exact<Ticks>(bytes, value, levels);
    }

    static Error write_json(JsonWriter& out, const Value& value) {
        out.quoted(count(value));
        return Error::None;
    }

    static Error read_json(JsonReader& in, Value& value, int levels) {
        std::int64_t ticks = 0;
        if (const Error error = I64::read_json(in, ticks, levels); error != Error::None) {
            return error;
        }
        value = of(ticks);
        return Error::None;
    }

    static Error write_key(JsonWriter& out, const Value& value) {
        return write_json(out, value);
    }

    static Error read_key(std::string_view text, Value& value) {
        std::int64_t ticks = 0;
        if (const Error error = I64::read_key(text, ticks); error != Error::None) {
            return error;
        }
        value = of(ticks);
        return Error::None;
    }
};

using MillitimeCodec = Ticks<Millitime>;
using MicrotimeCodec = Ticks<Microtime>;
using NanotimeCodec = Ticks<Nanotime>;
using DurationCodec = Ticks<Duration>;

/// A `timeofday`, which is a `u64` of nanoseconds since midnight, and its ISO 8601 time in JSON.
struct TimeOfDayCodec : FixedTraits<8> {
    using Value = TimeOfDay;

    static constexpr bool is_text_key = true;

    /// Checks if the `value` is less than a day.
    static bool is_valid(const Value& value) noexcept {
        return value.count() >= 0 && std::cmp_less(value.count(), detail::nanos_per_day);
    }

    static Error measure(const Value& value, std::size_t& len, int) noexcept {
        len += size;
        return is_valid(value) ? Error::None : Error::InvalidTimeOfDay;
    }

    static std::uint8_t* write(const Value& value, std::uint8_t* out) noexcept {
        return detail::store(out, static_cast<std::uint64_t>(value.count()));
    }

    static Error read_fixed(const std::uint8_t* p, Value& value, int) noexcept {
        const std::uint64_t nanos = detail::load_u64(p);
        if (nanos >= detail::nanos_per_day) {
            return Error::InvalidTimeOfDay;
        }
        value = Value(static_cast<Value::rep>(nanos));
        return Error::None;
    }

    static Error read(Bytes bytes, Value& value, int levels) noexcept {
        return read_exact<TimeOfDayCodec>(bytes, value, levels);
    }

    static Error write_json(JsonWriter& out, const Value& value) {
        return write_key(out, value);
    }

    static Error read_json(JsonReader& in, Value& value, int) {
        std::string text;
        if (const Error error = in.string(text); error != Error::None) {
            return error;
        }
        return read_key(text, value);
    }

    static Error write_key(JsonWriter& out, const Value& value) {
        if (!is_valid(value)) {
            return Error::InvalidTimeOfDay;
        }
        std::string text;
        detail::write_time_of_day(text, static_cast<std::uint64_t>(value.count()));
        out.string(text);
        return Error::None;
    }

    static Error read_key(std::string_view text, Value& value) {
        std::uint64_t nanos = 0;
        if (!detail::read_time_of_day(text, nanos)) {
            return Error::InvalidText;
        }
        value = Value(static_cast<Value::rep>(nanos));
        return Error::None;
    }
};

/// Gets the tag number of the `key` of a field or a case, which is only digits.
///
/// Returns 0 when the `key` isn't a tag number: from 1 to 65,535, with no leading zeros.
inline std::uint16_t parse_tag(std::string_view key) noexcept {
    if (key.empty() || key.size() > 5 || key[0] == '0') {
        return 0;
    }
    std::uint32_t tag = 0;
    for (const char c : key) {
        if (c < '0' || c > '9') {
            return 0;
        }
        tag = tag * 10 + static_cast<std::uint32_t>(c - '0');
    }
    return tag <= 0xFFFF ? static_cast<std::uint16_t>(tag) : 0;
}

/// An enum, which is the `u16` of its tag number, and its name in JSON, or its number if unknown.
///
/// # Note
/// - The tag number 0 isn't a case, so an absent optional enum is 0.
template <typename T>
struct Enum : FixedTraits<2> {
    using Value = T;

    static constexpr bool is_never_zero = true;
    static constexpr bool is_text_key = true;

    /// Gets the tag number of the `value`.
    static std::uint16_t tag(const Value& value) noexcept {
        return static_cast<std::uint16_t>(value);
    }

    static Error measure(const Value& value, std::size_t& len, int) noexcept {
        len += size;
        return tag(value) == 0 ? Error::InvalidEnum : Error::None;
    }

    static std::uint8_t* write(const Value& value, std::uint8_t* out) noexcept {
        return detail::store(out, tag(value));
    }

    static Error read_fixed(const std::uint8_t* p, Value& value, int) noexcept {
        const std::uint16_t number = detail::load_u16(p);
        value = static_cast<T>(number);
        return number == 0 ? Error::InvalidEnum : Error::None;
    }

    static Error read(Bytes bytes, Value& value, int levels) noexcept {
        return read_exact<Enum>(bytes, value, levels);
    }

    static Error write_json(JsonWriter& out, const Value& value) {
        if (tag(value) == 0) {
            return Error::InvalidEnum;
        }
        const std::string_view name = EnumCases<T>::name(value);
        if (name.empty()) {
            out.number(tag(value));
        } else {
            out.string(name);
        }
        return Error::None;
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
        if (number.kind != JsonNumber::Kind::Unsigned || number.u == 0 || number.u > 0xFFFF) {
            return Error::InvalidJson;
        }
        value = static_cast<T>(number.u);
        return Error::None;
    }

    static Error write_key(JsonWriter& out, const Value& value) {
        if (tag(value) == 0) {
            return Error::InvalidEnum;
        }
        const std::string_view name = EnumCases<T>::name(value);
        if (name.empty()) {
            out.quoted(tag(value));
        } else {
            out.string(name);
        }
        return Error::None;
    }

    static Error read_key(std::string_view text, Value& value) {
        if (EnumCases<T>::from_name(text, value)) {
            return Error::None;
        }
        const std::uint16_t number = parse_tag(text);
        if (number == 0) {
            return Error::UnknownCase;
        }
        value = static_cast<T>(number);
        return Error::None;
    }
};

} // namespace proto_packet::codec
