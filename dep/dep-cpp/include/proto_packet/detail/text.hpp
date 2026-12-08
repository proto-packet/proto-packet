#pragma once

#include <array>
#include <charconv>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <string>
#include <string_view>
#include <system_error>
#include <vector>

#include <proto_packet/detail/bytes.hpp>
#include <proto_packet/types.hpp>

namespace proto_packet::detail {

/// The digits of a float in its shortest form, & the exponent of its first digit.
struct FloatDigits {
    /// The digits, with no trailing zeros.
    std::array<char, 24> digits;

    /// The number of digits.
    int count;

    /// The power of ten of the first digit. (ex: 2 for `123.0`)
    int exponent;
};

/// Gets the shortest digits of the finite, non-zero `value`, that read back as it.
template <typename F>
FloatDigits float_digits(F value) noexcept {
    std::array<char, 48> text{};
    const std::to_chars_result result =
        std::to_chars(text.data(), text.data() + text.size(), value, std::chars_format::scientific);
    const char* p = text.data();
    FloatDigits digits = {};
    std::size_t count = 0;
    digits.digits[count++] = *p++;
    if (*p == '.') {
        ++p;
        while (*p != 'e') {
            digits.digits[count++] = *p++;
        }
    }
    digits.count = static_cast<int>(count);
    ++p;
    const bool is_negative = *p == '-';
    ++p;
    while (p != result.ptr) {
        digits.exponent = digits.exponent * 10 + (*p++ - '0');
    }
    if (is_negative) {
        digits.exponent = -digits.exponent;
    }
    return digits;
}

/// Writes the shortest text of the finite `value`, as serde_json writes it. (ex: `1.5e+300`)
///
/// # Note
/// - A float with its first digit at a power of ten from `fixed_min` to `fixed_max` is fixed.
/// - A fixed float has a fraction, even if it is `.0`, & any other has an exponent.
template <typename F>
void write_float(std::string& out, F value, int fixed_min, int fixed_max) {
    if (value == F{}) {
        out += "0.0";
        return;
    }
    if (value < F{}) {
        out += '-';
        value = -value;
    }
    const FloatDigits d = float_digits(value);
    const std::string_view digits(d.digits.data(), static_cast<std::size_t>(d.count));
    const int e = d.exponent;
    if (e >= fixed_min && e <= fixed_max) {
        if (d.count - 1 <= e) {
            const int zeros = e + 1 - d.count;
            out += digits;
            out.append(static_cast<std::size_t>(zeros), '0');
            out += ".0";
        } else if (e >= 0) {
            const auto point = static_cast<std::size_t>(e) + 1;
            out += slice(digits, 0, point);
            out += '.';
            out += slice(digits, point);
        } else {
            const int zeros = -e - 1;
            out += "0.";
            out.append(static_cast<std::size_t>(zeros), '0');
            out += digits;
        }
        return;
    }
    out += digits[0];
    if (d.count > 1) {
        out += '.';
        out += slice(digits, 1);
    }
    out += e < 0 ? "e-" : "e+";
    out += std::to_string(e < 0 ? -e : e);
}

/// Writes the text of the `value`.
inline void write_u128(std::string& out, u128 value) {
    std::array<char, 40> text{};
    std::size_t start = text.size();
    do {
        text[--start] = static_cast<char>('0' + static_cast<int>(value % 10));
        value /= 10;
    } while (value != 0);
    out.append(text.data() + start, text.size() - start);
}

/// Writes the text of the `value`.
inline void write_i128(std::string& out, i128 value) {
    if (value < 0) {
        out += '-';
        write_u128(out, static_cast<u128>(0) - static_cast<u128>(value));
    } else {
        write_u128(out, static_cast<u128>(value));
    }
}

/// Writes the text of the integer `value`.
template <typename T>
void write_integer(std::string& out, T value) {
    std::array<char, 24> text{};
    const std::to_chars_result result =
        std::to_chars(text.data(), text.data() + text.size(), value);
    out.append(text.data(), result.ptr);
}

/// Parses the digits of a number of up to the `max`, as Rust's `str::parse` does.
///
/// # Note
/// - The `negative` digits are of a number down to `-max - 1`.
inline bool parse_magnitude(std::string_view digits, u128 max, bool negative, u128& value) {
    if (digits.empty()) {
        return false;
    }
    const u128 limit = negative ? max + 1 : max;
    value = 0;
    for (const char c : digits) {
        if (c < '0' || c > '9') {
            return false;
        }
        const auto digit = static_cast<unsigned>(c - '0');
        if (value > (limit - digit) / 10) {
            return false;
        }
        value = value * 10 + digit;
    }
    return true;
}

/// Parses the `text` of an unsigned integer of up to the `max`, as Rust's `str::parse` does.
///
/// # Note
/// - The text may start with `+`, & has only digits after it.
inline bool parse_unsigned(std::string_view text, u128 max, u128& value) {
    if (!text.empty() && text[0] == '+') {
        text.remove_prefix(1);
    }
    return parse_magnitude(text, max, false, value);
}

/// Parses the `text` of a signed integer from `-max - 1` to the `max`, as Rust's `str::parse` does.
///
/// # Note
/// - The text may start with `+` or `-`, & has only digits after it.
inline bool parse_signed(std::string_view text, u128 max, i128& value) {
    const bool negative = !text.empty() && text[0] == '-';
    if (!text.empty() && (text[0] == '+' || text[0] == '-')) {
        text.remove_prefix(1);
    }
    u128 magnitude = 0;
    if (!parse_magnitude(text, max, negative, magnitude)) {
        return false;
    }
    value = negative ? static_cast<i128>(static_cast<u128>(0) - magnitude)
                     : static_cast<i128>(magnitude);
    return true;
}

/// The alphabet of base-64, with `+` & `/`.
inline constexpr std::string_view base64_alphabet =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Writes the base-64 text of the `n` bytes at `p`, with its `=` padding.
inline void write_base64(std::string& out, const std::uint8_t* p, std::size_t n) {
    out.reserve(out.size() + (n + 2) / 3 * 4);
    for (std::size_t i = 0; i < n; i += 3) {
        const std::size_t len = n - i < 3 ? n - i : 3;
        std::uint32_t bits = static_cast<std::uint32_t>(p[i]) << 16;
        if (len > 1) {
            bits |= static_cast<std::uint32_t>(p[i + 1]) << 8;
        }
        if (len > 2) {
            bits |= p[i + 2];
        }
        for (std::size_t k = 0; k < 4; ++k) {
            out += k <= len ? base64_alphabet[(bits >> (18 - 6 * k)) & 0x3F] : '=';
        }
    }
}

/// Gets the 6 bits of the base-64 character `c`, or -1 if it isn't one.
constexpr int base64_sextet(char c) noexcept {
    if (c >= 'A' && c <= 'Z') {
        return c - 'A';
    }
    if (c >= 'a' && c <= 'z') {
        return c - 'a' + 26;
    }
    if (c >= '0' && c <= '9') {
        return c - '0' + 52;
    }
    if (c == '+') {
        return 62;
    }
    return c == '/' ? 63 : -1;
}

/// Decodes the base-64 `text`, which has its `=` padding, into the `bytes`.
///
/// Returns `false` if the `text` isn't in the one form of its bytes.
///
/// # Note
/// - The bits after the last byte must be 0, so every byte string has one text.
inline bool read_base64(std::string_view text, std::vector<std::uint8_t>& bytes) {
    if (text.size() % 4 != 0) {
        return false;
    }
    bytes.clear();
    bytes.reserve(text.size() / 4 * 3);
    for (std::size_t i = 0; i < text.size(); i += 4) {
        const bool is_last = i + 4 == text.size();
        std::size_t padding = 0;
        while (padding < 4 && text[i + 3 - padding] == '=') {
            ++padding;
        }
        if (padding > 2 || (padding > 0 && !is_last)) {
            return false;
        }
        std::uint32_t bits = 0;
        for (std::size_t k = 0; k < 4 - padding; ++k) {
            const int sextet = base64_sextet(text[i + k]);
            if (sextet < 0) {
                return false;
            }
            bits = (bits << 6) | static_cast<std::uint32_t>(sextet);
        }
        bits <<= 6 * padding;
        const std::size_t len = 3 - padding;
        if ((bits & ((1U << (8 * padding)) - 1)) != 0) {
            return false;
        }
        for (std::size_t k = 0; k < len; ++k) {
            bytes.push_back(static_cast<std::uint8_t>(bits >> (16 - 8 * k)));
        }
    }
    return true;
}

/// Gets the days since 1970-01-01 of the `year`, the `month` & the `day`.
///
/// # Note
/// - This is the algorithm of Howard Hinnant's `days_from_civil`.
constexpr std::int64_t days_from_civil(std::int64_t year, unsigned month, unsigned day) noexcept {
    year -= month <= 2 ? 1 : 0;
    const std::int64_t era = (year >= 0 ? year : year - 399) / 400;
    const std::int64_t year_of_era = year - era * 400;
    const std::int64_t shifted = month > 2 ? month - 3 : month + 9;
    const std::int64_t day_of_year = (153 * shifted + 2) / 5 + day - 1;
    const std::int64_t day_of_era =
        year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    return era * 146097 + day_of_era - 719468;
}

/// A calendar date.
struct Civil {
    /// The year.
    std::int64_t year;

    /// The month, from 1 to 12.
    unsigned month;

    /// The day, from 1 to 31.
    unsigned day;
};

/// Gets the calendar date of the `days` since 1970-01-01.
///
/// # Note
/// - This is the algorithm of Howard Hinnant's `civil_from_days`.
constexpr Civil civil_from_days(std::int64_t days) noexcept {
    days += 719468;
    const std::int64_t era = (days >= 0 ? days : days - 146096) / 146097;
    const std::int64_t day_of_era = days - era * 146097;
    const std::int64_t year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146096) / 365;
    const std::int64_t day_of_year =
        day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    const std::int64_t shifted = (5 * day_of_year + 2) / 153;
    const auto day = static_cast<unsigned>(day_of_year - (153 * shifted + 2) / 5 + 1);
    const auto month = static_cast<unsigned>(shifted < 10 ? shifted + 3 : shifted - 9);
    return Civil{
        .year = year_of_era + era * 400 + (month <= 2 ? 1 : 0), .month = month, .day = day};
}

/// Writes the `value` with at least `width` digits.
inline void write_padded(std::string& out, std::uint64_t value, std::size_t width) {
    std::array<char, 24> text{};
    const std::to_chars_result result =
        std::to_chars(text.data(), text.data() + text.size(), value);
    const auto len = static_cast<std::size_t>(result.ptr - text.data());
    if (len < width) {
        out.append(width - len, '0');
    }
    out.append(text.data(), len);
}

/// Writes the ISO 8601 calendar date of the `days` since 1970-01-01. (ex: `2026-11-22`)
///
/// # Note
/// - A year before 0 or after 9999 has a sign & at least 4 digits. (ex: `-0001-01-01`)
inline void write_date(std::string& out, std::int32_t days) {
    const Civil civil = civil_from_days(days);
    if (civil.year < 0) {
        out += '-';
    } else if (civil.year > 9999) {
        out += '+';
    }
    write_padded(out, static_cast<std::uint64_t>(civil.year < 0 ? -civil.year : civil.year), 4);
    out += '-';
    write_padded(out, civil.month, 2);
    out += '-';
    write_padded(out, civil.day, 2);
}

/// Parses the `digits`, which are only ASCII digits.
inline bool parse_digits(std::string_view digits, std::uint64_t& value) noexcept {
    if (digits.empty() || digits.size() > 18) {
        return false;
    }
    value = 0;
    for (const char c : digits) {
        if (c < '0' || c > '9') {
            return false;
        }
        value = value * 10 + static_cast<std::uint64_t>(c - '0');
    }
    return true;
}

/// Parses the ISO 8601 calendar date `text` into the `days` since 1970-01-01.
///
/// Returns `false` if the `text` isn't the one text of a day in the range of a `date`.
inline bool read_date(std::string_view text, std::int32_t& days) {
    std::int64_t sign = 0;
    if (!text.empty() && (text[0] == '-' || text[0] == '+')) {
        sign = text[0] == '-' ? -1 : 1;
        text.remove_prefix(1);
    }
    const std::size_t first = text.find('-');
    const std::size_t second = first == std::string_view::npos ? first : text.find('-', first + 1);
    if (second == std::string_view::npos || text.find('-', second + 1) != std::string_view::npos) {
        return false;
    }
    const std::string_view year_text = slice(text, 0, first);
    const std::string_view month_text = slice(text, first + 1, second - first - 1);
    const std::string_view day_text = slice(text, second + 1);
    if (year_text.size() < 4 || year_text.size() > 7 || month_text.size() != 2 ||
        day_text.size() != 2 || (year_text.size() > 4 && year_text[0] == '0')) {
        return false;
    }
    std::uint64_t year = 0;
    std::uint64_t month = 0;
    std::uint64_t day = 0;
    if (!parse_digits(year_text, year) || !parse_digits(month_text, month) ||
        !parse_digits(day_text, day)) {
        return false;
    }
    const std::int64_t signed_year = (sign == 0 ? 1 : sign) * static_cast<std::int64_t>(year);
    if ((sign != 0) == (signed_year >= 0 && signed_year <= 9999)) {
        return false;
    }
    if (month < 1 || month > 12 || day < 1) {
        return false;
    }
    const bool is_leap = signed_year % 4 == 0 && (signed_year % 100 != 0 || signed_year % 400 == 0);
    constexpr std::array<unsigned, 12> month_days = {31, 28, 31, 30, 31, 30,
                                                     31, 31, 30, 31, 30, 31};
    const unsigned max_day = month == 2 && is_leap ? 29 : month_days[month - 1];
    if (day > max_day) {
        return false;
    }
    const std::int64_t value =
        days_from_civil(signed_year, static_cast<unsigned>(month), static_cast<unsigned>(day));
    if (value < INT32_MIN || value > INT32_MAX) {
        return false;
    }
    days = static_cast<std::int32_t>(value);
    return true;
}

/// The nanoseconds of a second.
inline constexpr std::uint64_t nanos_per_second = 1000000000;

/// The nanoseconds of a day.
inline constexpr std::uint64_t nanos_per_day = 86400 * nanos_per_second;

/// Writes the ISO 8601 text of the time of day of the `nanos` since midnight. (ex: `09:30:00.25`)
///
/// # Note
/// - The fraction of a second has no trailing zeros, & a time without one has no fraction.
inline void write_time_of_day(std::string& out, std::uint64_t nanos) {
    const std::uint64_t seconds = nanos / nanos_per_second;
    write_padded(out, seconds / 3600, 2);
    out += ':';
    write_padded(out, seconds / 60 % 60, 2);
    out += ':';
    write_padded(out, seconds % 60, 2);
    std::uint64_t fraction = nanos % nanos_per_second;
    if (fraction != 0) {
        std::size_t width = 9;
        while (fraction % 10 == 0) {
            fraction /= 10;
            --width;
        }
        out += '.';
        write_padded(out, fraction, width);
    }
}

/// Parses the ISO 8601 time of day `text`, with a fraction of up to 9 digits, into `nanos`.
///
/// Returns `false` if the `text` isn't a time of day. (ex: `24:00:00`)
inline bool read_time_of_day(std::string_view text, std::uint64_t& nanos) {
    std::uint64_t fraction = 0;
    const std::size_t dot = text.find('.');
    if (dot != std::string_view::npos) {
        const std::string_view digits = slice(text, dot + 1);
        if (digits.size() > 9 || !parse_digits(digits, fraction)) {
            return false;
        }
        for (std::size_t i = digits.size(); i < 9; ++i) {
            fraction *= 10;
        }
        text = slice(text, 0, dot);
    }
    std::uint64_t hour = 0;
    std::uint64_t minute = 0;
    std::uint64_t second = 0;
    if (text.size() != 8 || text[2] != ':' || text[5] != ':' ||
        !parse_digits(slice(text, 0, 2), hour) || !parse_digits(slice(text, 3, 2), minute) ||
        !parse_digits(slice(text, 6, 2), second)) {
        return false;
    }
    if (hour >= 24 || minute >= 60 || second >= 60) {
        return false;
    }
    nanos = ((hour * 60 + minute) * 60 + second) * nanos_per_second + fraction;
    return true;
}

/// Writes the hyphenated, lowercase text of the `uuid`.
inline void write_uuid(std::string& out, const Uuid& uuid) {
    constexpr std::string_view hex = "0123456789abcdef";
    for (std::size_t i = 0; i < 16; ++i) {
        if (i == 4 || i == 6 || i == 8 || i == 10) {
            out += '-';
        }
        out += hex[uuid.bytes[i] >> 4];
        out += hex[uuid.bytes[i] & 0xF];
    }
}

/// Gets the value of the hex digit `c`, or -1 if it isn't one.
constexpr int hex_digit(char c) noexcept {
    if (c >= '0' && c <= '9') {
        return c - '0';
    }
    if (c >= 'a' && c <= 'f') {
        return c - 'a' + 10;
    }
    return c >= 'A' && c <= 'F' ? c - 'A' + 10 : -1;
}

/// Parses the 32 hex digits of a uuid, with no hyphens.
inline bool read_uuid_hex(std::string_view hex, Uuid& uuid) {
    for (std::size_t i = 0; i < 16; ++i) {
        const int high = hex_digit(hex[2 * i]);
        const int low = hex_digit(hex[2 * i + 1]);
        if (high < 0 || low < 0) {
            return false;
        }
        uuid.bytes[i] = static_cast<std::uint8_t>(high << 4 | low);
    }
    return true;
}

/// Parses the text of a uuid, as Rust's `uuid` crate does.
///
/// # Note
/// - The text is 32 hex digits, or hyphenated, braced or a URN. (ex: `urn:uuid:...`)
inline bool read_uuid(std::string_view text, Uuid& uuid) {
    if (text.size() == 32) {
        return read_uuid_hex(text, uuid);
    }
    if (text.size() == 38 && text.front() == '{' && text.back() == '}') {
        text = slice(text, 1, 36);
    } else if (text.size() == 45) {
        constexpr std::string_view prefix = "urn:uuid:";
        for (std::size_t i = 0; i < prefix.size(); ++i) {
            const char c = text[i];
            if ((c >= 'A' && c <= 'Z' ? static_cast<char>(c - 'A' + 'a') : c) != prefix[i]) {
                return false;
            }
        }
        text = slice(text, prefix.size());
    }
    if (text.size() != 36 || text[8] != '-' || text[13] != '-' || text[18] != '-' ||
        text[23] != '-') {
        return false;
    }
    std::string hex;
    hex.reserve(32);
    for (const char c : text) {
        if (c != '-') {
            hex += c;
        }
    }
    return hex.size() == 32 && read_uuid_hex(hex, uuid);
}

} // namespace proto_packet::detail
