#pragma once

#include <charconv>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <string>
#include <string_view>
#include <system_error>

#include <proto_packet/detail/bytes.hpp>
#include <proto_packet/detail/text.hpp>
#include <proto_packet/error.hpp>

namespace proto_packet {

/// A writer of compact JSON text, as serde_json writes it.
class JsonWriter {
public:
    /// Creates a writer that appends to the `text`.
    explicit JsonWriter(std::string& text) noexcept
        : text_(text) {}

    /// Gets the text.
    std::string& text() noexcept {
        return text_;
    }

    /// Writes the character `c`.
    void put(char c) {
        text_ += c;
    }

    /// Writes the raw `text`.
    void raw(std::string_view text) {
        text_ += text;
    }

    /// Writes a `,` before each value but the first. Sets `first` to `false`.
    void comma(bool& first) {
        if (!first) {
            text_ += ',';
        }
        first = false;
    }

    /// Writes the key `name` of an object, and its `:`.
    void key(std::string_view name) {
        string(name);
        text_ += ':';
    }

    /// Writes the `text` as a JSON string. The `text` must be well-formed UTF-8.
    void string(std::string_view text) {
        static constexpr std::string_view hex = "0123456789abcdef";
        text_ += '"';
        std::size_t start = 0;
        for (std::size_t i = 0; i < text.size(); ++i) {
            const auto c = static_cast<unsigned char>(text[i]);
            if (c >= 0x20 && c != '"' && c != '\\') {
                continue;
            }
            text_.append(text.substr(start, i - start));
            start = i + 1;
            switch (c) {
                case '"':
                    text_ += "\\\"";
                    break;
                case '\\':
                    text_ += "\\\\";
                    break;
                case '\b':
                    text_ += "\\b";
                    break;
                case '\f':
                    text_ += "\\f";
                    break;
                case '\n':
                    text_ += "\\n";
                    break;
                case '\r':
                    text_ += "\\r";
                    break;
                case '\t':
                    text_ += "\\t";
                    break;
                default:
                    text_ += "\\u00";
                    text_ += hex[c >> 4];
                    text_ += hex[c & 0xF];
                    break;
            }
        }
        text_.append(text.substr(start));
        text_ += '"';
    }

    /// Writes the integer `value` as a number.
    template <typename T>
    void number(T value) {
        detail::write_integer(text_, value);
    }

    /// Writes the integer `value` as a string.
    template <typename T>
    void quoted(T value) {
        text_ += '"';
        if constexpr (std::is_same_v<T, u128>) {
            detail::write_u128(text_, value);
        } else if constexpr (std::is_same_v<T, i128>) {
            detail::write_i128(text_, value);
        } else {
            detail::write_integer(text_, value);
        }
        text_ += '"';
    }

    /// Writes the `value` as a number, or as the text of its name if it isn't finite.
    template <typename F>
    void floating(F value) {
        if (std::isnan(value)) {
            text_ += "\"NaN\"";
        } else if (std::isinf(value)) {
            text_ += value > 0 ? "\"Infinity\"" : "\"-Infinity\"";
        } else if constexpr (sizeof(F) == 4) {
            detail::write_float(text_, value, -6, 12);
        } else {
            detail::write_float(text_, value, -5, 15);
        }
    }

    /// Writes the `n` bytes at `p` as base-64 text.
    void base64(const std::uint8_t* p, std::size_t n) {
        text_ += '"';
        detail::write_base64(text_, p, n);
        text_ += '"';
    }

private:
    std::string& text_;
};

/// A JSON number, as serde_json reads it.
struct JsonNumber {
    /// The kind of a number.
    enum class Kind : std::uint8_t {
        /// An integer from 0 to `u64::MAX`.
        Unsigned,

        /// A negative integer from `i64::MIN`.
        Signed,

        /// Any other number. (ex: `1.5`, `1e3`, `-0` or `1e30`)
        Float,
    };

    /// The kind.
    Kind kind = Kind::Unsigned;

    /// The value of an unsigned integer.
    std::uint64_t u = 0;

    /// The value of a signed integer.
    std::int64_t i = 0;

    /// The value of a float.
    double f = 0;
};

/// A reader of JSON text, one value at a time.
///
/// # Note
/// - The text must be well-formed UTF-8.
/// - Arrays and objects nest less than 128 deep, as in serde_json.
class JsonReader {
public:
    /// Creates a reader of the `text`.
    explicit JsonReader(std::string_view text) noexcept
        : text_(text) {}

    /// Gets the next character that isn't white space, or 0 at the end.
    char peek() noexcept {
        skip_space();
        return pos_ < text_.size() ? text_[pos_] : '\0';
    }

    /// Checks that the text has nothing but white space left.
    Error finish() noexcept {
        return peek() == '\0' && pos_ == text_.size() ? Error::None : Error::InvalidJson;
    }

    /// Reads a `null`, if it is next. Returns `true` if it was.
    bool null() noexcept {
        if (peek() == 'n' && detail::slice(text_, pos_, 4) == "null") {
            pos_ += 4;
            return true;
        }
        return false;
    }

    /// Reads a `true` or a `false` into the `value`.
    Error boolean(bool& value) noexcept {
        const char c = peek();
        if (c == 't' && detail::slice(text_, pos_, 4) == "true") {
            pos_ += 4;
            value = true;
            return Error::None;
        }
        if (c == 'f' && detail::slice(text_, pos_, 5) == "false") {
            pos_ += 5;
            value = false;
            return Error::None;
        }
        return Error::InvalidJson;
    }

    /// Starts an array.
    Error begin_array() noexcept {
        return begin('[');
    }

    /// Moves to the next element of an array. Sets `more` to `false` at its end.
    Error next_element(bool& more) noexcept {
        return next(']', more);
    }

    /// Starts an object.
    Error begin_object() noexcept {
        return begin('{');
    }

    /// Reads the next key of an object, and its `:`. Sets `more` to `false` at its end.
    ///
    /// # Note
    /// - The `key` is in the text or in the `scratch`.
    Error next_key(bool& more, std::string_view& key, std::string& scratch) {
        if (const Error error = next('}', more); error != Error::None || !more) {
            return error;
        }
        if (const Error error = string(key, scratch); error != Error::None) {
            return error;
        }
        if (peek() != ':') {
            return Error::InvalidJson;
        }
        ++pos_;
        return Error::None;
    }

    /// Reads a string into the `value`, which is in the text or in the `scratch`.
    Error string(std::string_view& value, std::string& scratch) {
        if (peek() != '"') {
            return Error::InvalidJson;
        }
        const std::size_t start = ++pos_;
        while (pos_ < text_.size()) {
            const auto c = static_cast<unsigned char>(text_[pos_]);
            if (c == '"') {
                value = detail::slice(text_, start, pos_++ - start);
                return Error::None;
            }
            if (c == '\\') {
                scratch.assign(detail::slice(text_, start, pos_ - start));
                return escaped_string(value, scratch);
            }
            if (c < 0x20) {
                return Error::InvalidJson;
            }
            ++pos_;
        }
        return Error::InvalidJson;
    }

    /// Reads a string into the `value`.
    Error string(std::string& value) {
        std::string_view view;
        if (const Error error = string(view, value); error != Error::None) {
            return error;
        }
        if (view.data() != value.data()) {
            value.assign(view);
        }
        return Error::None;
    }

    /// Reads a number into the `number`.
    Error number(JsonNumber& number) noexcept {
        std::string_view text;
        bool is_float = false;
        if (const Error error = scan_number(text, is_float); error != Error::None) {
            return error;
        }
        return classify(text, text[0] == '-', is_float, number);
    }

    /// Reads the `text`, which is exactly a JSON number, into the `number`. (ex: a map key)
    static Error number_text(std::string_view text, JsonNumber& number) noexcept {
        if (text.empty() || (text[0] != '-' && (text[0] < '0' || text[0] > '9'))) {
            return Error::InvalidJson;
        }
        JsonReader reader(text);
        if (const Error error = reader.number(number); error != Error::None) {
            return error;
        }
        return reader.pos_ == text.size() ? Error::None : Error::InvalidJson;
    }

    /// Skips the next value, which must be valid JSON.
    Error skip() {
        const char c = peek();
        if (c == '{' || c == '[') {
            return skip_container(c);
        }
        if (c == '"') {
            std::string_view value;
            return string(value, scratch_);
        }
        if (c == 't' || c == 'f') {
            bool value = false;
            return boolean(value);
        }
        if (null()) {
            return Error::None;
        }
        std::string_view text;
        bool is_float = false;
        return scan_number(text, is_float);
    }

private:
    /// Skips the white space.
    void skip_space() noexcept {
        while (pos_ < text_.size()) {
            const char c = text_[pos_];
            if (c != ' ' && c != '\t' && c != '\n' && c != '\r') {
                return;
            }
            ++pos_;
        }
    }

    /// Reads the `text` of a number, which `is_float` if it has a point or an exponent.
    Error scan_number(std::string_view& text, bool& is_float) noexcept {
        const char c = peek();
        if (c != '-' && (c < '0' || c > '9')) {
            return Error::InvalidJson;
        }
        const std::size_t start = pos_;
        pos_ += c == '-' ? 1 : 0;
        if (!digits(true)) {
            return Error::InvalidJson;
        }
        is_float = false;
        if (pos_ < text_.size() && text_[pos_] == '.') {
            ++pos_;
            if (!digits(false)) {
                return Error::InvalidJson;
            }
            is_float = true;
        }
        if (pos_ < text_.size() && (text_[pos_] == 'e' || text_[pos_] == 'E')) {
            ++pos_;
            if (pos_ < text_.size() && (text_[pos_] == '+' || text_[pos_] == '-')) {
                ++pos_;
            }
            if (!digits(false)) {
                return Error::InvalidJson;
            }
            is_float = true;
        }
        text = detail::slice(text_, start, pos_ - start);
        return Error::None;
    }

    /// Starts an array or an object with the `open` character.
    Error begin(char open) noexcept {
        if (peek() != open) {
            return Error::InvalidJson;
        }
        if (++depth_ >= max_depth) {
            return Error::InvalidJson;
        }
        ++pos_;
        first_ = true;
        return Error::None;
    }

    /// Moves to the next value of an array or an object that ends with `close`.
    Error next(char close, bool& more) noexcept {
        const char c = peek();
        if (c == close) {
            ++pos_;
            --depth_;
            first_ = false;
            more = false;
            return Error::None;
        }
        if (!first_) {
            if (c != ',') {
                return Error::InvalidJson;
            }
            ++pos_;
        }
        first_ = false;
        more = true;
        return Error::None;
    }

    /// Skips an array or an object that starts with `open`.
    Error skip_container(char open) {
        if (const Error error = begin(open); error != Error::None) {
            return error;
        }
        bool more = true;
        while (true) {
            if (open == '{') {
                std::string_view key;
                if (const Error error = next_key(more, key, scratch_); error != Error::None) {
                    return error;
                }
            } else if (const Error error = next(']', more); error != Error::None) {
                return error;
            }
            if (!more) {
                return Error::None;
            }
            if (const Error error = skip(); error != Error::None) {
                return error;
            }
        }
    }

    /// Reads the rest of a string with escapes into the `scratch`, which has its start.
    Error escaped_string(std::string_view& value, std::string& scratch) {
        while (pos_ < text_.size()) {
            const auto c = static_cast<unsigned char>(text_[pos_++]);
            if (c == '"') {
                value = scratch;
                return Error::None;
            }
            if (c < 0x20) {
                return Error::InvalidJson;
            }
            if (c != '\\') {
                scratch += static_cast<char>(c);
                continue;
            }
            if (const Error error = escape(scratch); error != Error::None) {
                return error;
            }
        }
        return Error::InvalidJson;
    }

    /// Reads the escape after a `\` into the `scratch`.
    Error escape(std::string& scratch) {
        if (pos_ >= text_.size()) {
            return Error::InvalidJson;
        }
        switch (text_[pos_++]) {
            case '"':
                scratch += '"';
                return Error::None;
            case '\\':
                scratch += '\\';
                return Error::None;
            case '/':
                scratch += '/';
                return Error::None;
            case 'b':
                scratch += '\b';
                return Error::None;
            case 'f':
                scratch += '\f';
                return Error::None;
            case 'n':
                scratch += '\n';
                return Error::None;
            case 'r':
                scratch += '\r';
                return Error::None;
            case 't':
                scratch += '\t';
                return Error::None;
            case 'u':
                return unicode_escape(scratch);
            default:
                return Error::InvalidJson;
        }
    }

    /// Reads the 4 hex digits of a `\u` escape into the `unit`.
    bool hex4(std::uint32_t& unit) noexcept {
        if (text_.size() - pos_ < 4) {
            return false;
        }
        unit = 0;
        for (std::size_t i = 0; i < 4; ++i) {
            const int digit = detail::hex_digit(text_[pos_ + i]);
            if (digit < 0) {
                return false;
            }
            unit = unit << 4 | static_cast<std::uint32_t>(digit);
        }
        pos_ += 4;
        return true;
    }

    /// Reads a `\u` escape, and a second one for a surrogate pair, into the `scratch`.
    Error unicode_escape(std::string& scratch) {
        std::uint32_t c = 0;
        if (!hex4(c) || (c >= 0xDC00 && c <= 0xDFFF)) {
            return Error::InvalidJson;
        }
        if (c >= 0xD800 && c <= 0xDBFF) {
            std::uint32_t low = 0;
            if (detail::slice(text_, pos_, 2) != "\\u") {
                return Error::InvalidJson;
            }
            pos_ += 2;
            if (!hex4(low) || low < 0xDC00 || low > 0xDFFF) {
                return Error::InvalidJson;
            }
            c = 0x10000 + ((c - 0xD800) << 10) + (low - 0xDC00);
        }
        append_utf8(scratch, c);
        return Error::None;
    }

    /// Appends the UTF-8 of the scalar value `c`.
    static void append_utf8(std::string& text, std::uint32_t c) {
        if (c < 0x80) {
            text += static_cast<char>(c);
        } else if (c < 0x800) {
            text += static_cast<char>(0xC0 | c >> 6);
            text += static_cast<char>(0x80 | (c & 0x3F));
        } else if (c < 0x10000) {
            text += static_cast<char>(0xE0 | c >> 12);
            text += static_cast<char>(0x80 | (c >> 6 & 0x3F));
            text += static_cast<char>(0x80 | (c & 0x3F));
        } else {
            text += static_cast<char>(0xF0 | c >> 18);
            text += static_cast<char>(0x80 | (c >> 12 & 0x3F));
            text += static_cast<char>(0x80 | (c >> 6 & 0x3F));
            text += static_cast<char>(0x80 | (c & 0x3F));
        }
    }

    /// Reads the digits of a number. The `is_integer` digits have no leading zero.
    bool digits(bool is_integer) noexcept {
        const std::size_t start = pos_;
        while (pos_ < text_.size() && text_[pos_] >= '0' && text_[pos_] <= '9') {
            ++pos_;
        }
        if (pos_ == start) {
            return false;
        }
        return !is_integer || text_[start] != '0' || pos_ - start == 1;
    }

    /// Gets the kind and the value of the number `text`, as serde_json does.
    static Error classify(std::string_view text, bool negative, bool is_float, JsonNumber& number) {
        if (!is_float) {
            u128 magnitude = 0;
            const std::string_view digits = detail::slice(text, negative ? 1 : 0);
            if (detail::parse_magnitude(digits, UINT64_MAX, false, magnitude)) {
                const auto value = static_cast<std::uint64_t>(magnitude);
                if (!negative) {
                    number.kind = JsonNumber::Kind::Unsigned;
                    number.u = value;
                    return Error::None;
                }
                if (value != 0 && value <= static_cast<std::uint64_t>(INT64_MAX) + 1) {
                    number.kind = JsonNumber::Kind::Signed;
                    number.i = static_cast<std::int64_t>(0 - value);
                    return Error::None;
                }
                number.kind = JsonNumber::Kind::Float;
                number.f = -static_cast<double>(value);
                return Error::None;
            }
        }
        number.kind = JsonNumber::Kind::Float;
        return parse_float(text, number.f);
    }

    /// Parses the float `text`, which is too large if it is out of the range of an `f64`.
    static Error parse_float(std::string_view text, double& value) noexcept {
        const std::from_chars_result result =
            std::from_chars(text.data(), text.data() + text.size(), value);
        if (result.ec == std::errc()) {
            return Error::None;
        }
        if (result.ec != std::errc::result_out_of_range || is_large(text)) {
            return Error::InvalidJson;
        }
        value = text[0] == '-' ? -0.0 : 0.0;
        return Error::None;
    }

    /// Checks if the number `text` is at least 1, so being out of range is an overflow.
    static bool is_large(std::string_view text) noexcept {
        if (text[0] == '-') {
            text.remove_prefix(1);
        }
        const std::size_t e = text.find_first_of("eE");
        const std::string_view mantissa = detail::slice(text, 0, e);
        const std::size_t dot = mantissa.find('.');
        const std::string_view integer = detail::slice(mantissa, 0, dot);
        constexpr std::int64_t max_exp = 1000000000000;
        std::int64_t place = 0;
        if (integer == "0") {
            if (dot == std::string_view::npos) {
                return false;
            }
            const std::string_view fraction = detail::slice(mantissa, integer.size() + 1);
            const std::size_t first = fraction.find_first_not_of('0');
            if (first == std::string_view::npos) {
                return false;
            }
            place = first >= static_cast<std::size_t>(max_exp)
                        ? -max_exp
                        : -static_cast<std::int64_t>(first) - 1;
        } else {
            const std::size_t digits = integer.size() - 1;
            place = digits >= static_cast<std::size_t>(max_exp)
                        ? max_exp
                        : static_cast<std::int64_t>(digits);
        }
        std::int64_t exponent = 0;
        if (e != std::string_view::npos) {
            std::string_view digits = detail::slice(text, e + 1);
            const bool is_negative = digits[0] == '-';
            if (digits[0] == '+' || digits[0] == '-') {
                digits.remove_prefix(1);
            }
            for (const char c : digits) {
                exponent = (std::min)(exponent * 10 + (c - '0'), max_exp);
            }
            exponent = is_negative ? -exponent : exponent;
        }
        return place + exponent >= 0;
    }

    /// The most arrays and objects that nest, plus one, as in serde_json.
    static constexpr int max_depth = 128;

    std::string_view text_;
    std::size_t pos_ = 0;
    int depth_ = 0;
    bool first_ = false;
    std::string scratch_;
};

} // namespace proto_packet
