#pragma once

#include <algorithm>
#include <bit>
#include <compare>
#include <cstddef>
#include <cstdint>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include <proto_packet/types.hpp>

namespace proto_packet::detail {

/// An unsigned integer of any size, for the exact math of the decimal text of large types.
///
/// # Note
/// - The limbs are little-endian, and the last one is never 0, so 0 has no limbs.
/// - It is slow, so it is only for text, never for the encoding.
class BigUint {
public:
    /// Creates the integer 0.
    BigUint() = default;

    /// Creates the integer with the `value`.
    static BigUint from_u128(u128 value) {
        BigUint result;
        while (value != 0) {
            result.limbs_.push_back(static_cast<std::uint32_t>(value));
            value >>= 32;
        }
        return result;
    }

    /// Creates the integer with the `n` little-endian bytes at `p`.
    static BigUint from_le_bytes(const std::uint8_t* p, std::size_t n) {
        BigUint result;
        result.limbs_.resize((n + 3) / 4);
        for (std::size_t i = 0; i < n; ++i) {
            result.limbs_[i / 4] |= std::uint32_t{p[i]} << (8 * (i % 4));
        }
        result.trim();
        return result;
    }

    /// Parses the decimal `digits`, which must all be ASCII digits.
    static BigUint from_digits(std::string_view digits) {
        BigUint result;
        while (!digits.empty()) {
            const std::size_t len = std::min<std::size_t>(digits.size(), 9);
            std::uint32_t part = 0;
            std::uint32_t scale = 1;
            for (const char digit : digits.substr(0, len)) {
                part = part * 10 + static_cast<std::uint32_t>(digit - '0');
                scale *= 10;
            }
            result.mul_add_small(scale, part);
            digits.remove_prefix(len);
        }
        return result;
    }

    friend bool operator==(const BigUint& a, const BigUint& b) = default;

    friend std::strong_ordering operator<=>(const BigUint& a, const BigUint& b) noexcept {
        if (a.limbs_.size() != b.limbs_.size()) {
            return a.limbs_.size() <=> b.limbs_.size();
        }
        for (std::size_t i = a.limbs_.size(); i > 0; --i) {
            if (a.limbs_[i - 1] != b.limbs_[i - 1]) {
                return a.limbs_[i - 1] <=> b.limbs_[i - 1];
            }
        }
        return std::strong_ordering::equal;
    }

    /// Checks if the integer is 0.
    bool is_zero() const noexcept {
        return limbs_.empty();
    }

    /// Gets the number of bits up to the highest 1 bit, which is 0 for 0.
    std::int64_t bit_len() const noexcept {
        if (limbs_.empty()) {
            return 0;
        }
        return static_cast<std::int64_t>(limbs_.size() * 32) - std::countl_zero(limbs_.back());
    }

    /// Gets the little-endian bytes, with no zero bytes at the end.
    std::vector<std::uint8_t> to_le_bytes() const {
        std::vector<std::uint8_t> bytes;
        bytes.reserve(limbs_.size() * 4);
        for (const std::uint32_t limb : limbs_) {
            for (int i = 0; i < 4; ++i) {
                bytes.push_back(static_cast<std::uint8_t>(limb >> (8 * i)));
            }
        }
        while (!bytes.empty() && bytes.back() == 0) {
            bytes.pop_back();
        }
        return bytes;
    }

    /// Gets the decimal text, with no leading zeros.
    std::string to_digits() const {
        BigUint rest = *this;
        std::vector<std::uint32_t> parts;
        while (!rest.is_zero()) {
            parts.push_back(rest.div_rem_small(1000000000));
        }
        if (parts.empty()) {
            return "0";
        }
        std::string text = std::to_string(parts.back());
        for (std::size_t i = parts.size() - 1; i > 0; --i) {
            const std::string part = std::to_string(parts[i - 1]);
            text.append(9 - part.size(), '0');
            text += part;
        }
        return text;
    }

    /// Multiplies the integer by the `factor` and adds the `addend`.
    void mul_add_small(std::uint32_t factor, std::uint32_t addend) {
        std::uint64_t carry = addend;
        for (std::uint32_t& limb : limbs_) {
            const std::uint64_t product = std::uint64_t{limb} * factor + carry;
            limb = static_cast<std::uint32_t>(product);
            carry = product >> 32;
        }
        if (carry != 0) {
            limbs_.push_back(static_cast<std::uint32_t>(carry));
        }
        trim();
    }

    /// Multiplies the integer by `10` to the power of `exp`.
    void mul_pow10(std::int64_t exp) {
        for (; exp >= 9; exp -= 9) {
            mul_add_small(1000000000, 0);
        }
        std::uint32_t factor = 1;
        for (; exp > 0; --exp) {
            factor *= 10;
        }
        mul_add_small(factor, 0);
    }

    /// Divides the integer by the `divisor`, which isn't 0. Returns the remainder.
    std::uint32_t div_rem_small(std::uint32_t divisor) {
        std::uint64_t rem = 0;
        for (std::size_t i = limbs_.size(); i > 0; --i) {
            const std::uint64_t value = rem << 32 | limbs_[i - 1];
            limbs_[i - 1] = static_cast<std::uint32_t>(value / divisor);
            rem = value % divisor;
        }
        trim();
        return static_cast<std::uint32_t>(rem);
    }

    /// Shifts the integer left by the `bits`.
    void shl(std::int64_t bits) {
        if (is_zero()) {
            return;
        }
        const auto limbs = static_cast<std::size_t>(bits / 32);
        const auto shift = static_cast<unsigned>(bits % 32);
        if (shift != 0) {
            std::uint32_t carry = 0;
            for (std::uint32_t& limb : limbs_) {
                const std::uint32_t next = limb >> (32 - shift);
                limb = limb << shift | carry;
                carry = next;
            }
            if (carry != 0) {
                limbs_.push_back(carry);
            }
        }
        limbs_.insert(limbs_.begin(), limbs, 0);
    }

    /// Adds the `other` integer to this one.
    void add_assign(const BigUint& other) {
        const std::size_t n = (std::max)(limbs_.size(), other.limbs_.size());
        if (limbs_.size() < n) {
            limbs_.resize(n, 0);
        }
        std::uint64_t carry = 0;
        for (std::size_t i = 0; i < n; ++i) {
            const std::uint64_t b = i < other.limbs_.size() ? other.limbs_[i] : 0U;
            const std::uint64_t sum = std::uint64_t{limbs_[i]} + b + carry;
            limbs_[i] = static_cast<std::uint32_t>(sum);
            carry = sum >> 32;
        }
        if (carry != 0) {
            limbs_.push_back(static_cast<std::uint32_t>(carry));
        }
        trim();
    }

    /// Subtracts the `other` integer, which isn't more than this one.
    void sub_assign(const BigUint& other) noexcept {
        bool borrow = false;
        for (std::size_t i = 0; i < limbs_.size(); ++i) {
            if (i >= other.limbs_.size() && !borrow) {
                break;
            }
            const std::uint64_t subtrahend =
                std::uint64_t{i < other.limbs_.size() ? other.limbs_[i] : 0U} + (borrow ? 1 : 0);
            borrow = limbs_[i] < subtrahend;
            limbs_[i] = static_cast<std::uint32_t>(limbs_[i] - subtrahend);
        }
        trim();
    }

    /// Divides the integer by the `divisor`. Returns the quotient and leaves the remainder.
    ///
    /// # Note
    /// - The `divisor` isn't 0, and the quotient is less than `2^128`.
    /// - It is a long division of one bit at a time, which is fast for a short quotient.
    u128 div_rem(const BigUint& divisor) {
        if (*this < divisor) {
            return 0;
        }
        const std::int64_t shift = bit_len() - divisor.bit_len();
        u128 quotient = 0;
        BigUint shifted = divisor;
        shifted.shl(shift);
        for (std::int64_t bit = shift; bit >= 0; --bit) {
            if (*this >= shifted) {
                sub_assign(shifted);
                quotient |= u128{1} << bit;
            }
            shifted.shr1();
        }
        return quotient;
    }

private:
    /// Shifts the integer right by one bit.
    void shr1() noexcept {
        std::uint32_t carry = 0;
        for (std::size_t i = limbs_.size(); i > 0; --i) {
            const std::uint32_t next = limbs_[i - 1] << 31;
            limbs_[i - 1] = limbs_[i - 1] >> 1 | carry;
            carry = next;
        }
        trim();
    }

    /// Removes the zero limbs at the end.
    void trim() noexcept {
        while (!limbs_.empty() && limbs_.back() == 0) {
            limbs_.pop_back();
        }
    }

    std::vector<std::uint32_t> limbs_;
};

/// A decimal number, which is its `digits` times `10^exp`.
///
/// # Note
/// - The digits are ASCII, with no leading and no trailing zeros, so 0 has no digits.
/// - It is the text of a number that is too precise for an `f64`. (ex: an `f128`)
struct Decimal {
    /// The maximum exact significant digits retained before folding remaining digits into a sticky digit.
    static constexpr std::size_t max_digits = 11600;

    /// The largest exponent of a parsed number, which any larger one is clamped to.
    ///
    /// # Note
    /// - No float type has a value near this, so a clamped number is still 0 or infinite.
    static constexpr std::int64_t max_exp = 1000000;

    /// The bound on the raw parsed exponent before adding the decimal-point shift.
    static constexpr std::int64_t max_raw_exp = 1000000000000;

    /// Checks if the number is negative.
    bool negative = false;

    /// The digits.
    std::string digits;

    /// The exponent of `10` that the digits are multiplied by.
    std::int64_t exp = 0;

    /// Creates the decimal of the `digits` times `10^exp`, without the zeros at either end.
    static Decimal of(bool negative, std::string_view digits, std::int64_t exp) {
        const std::size_t start = (std::min)(digits.find_first_not_of('0'), digits.size());
        const std::size_t last = digits.find_last_not_of('0');
        const std::size_t end = last == std::string_view::npos ? start : last + 1;
        return {.negative = negative,
                .digits = std::string(digits.substr(start, end - start)),
                .exp = exp + static_cast<std::int64_t>(digits.size() - end)};
    }

    /// Parses the `text` of a number. (ex: `-1.25e-3`)
    ///
    /// # Note
    /// - The text is an optional `-`, digits, an optional `.` and digits, and an optional exponent.
    /// - Leading and trailing zeros are trimmed on the input slices before allocation.
    /// - Significant digits past [max_digits] fold into a trailing sticky `'1'`.
    static std::optional<Decimal> parse(std::string_view text) {
        const bool negative = !text.empty() && text[0] == '-';
        text.remove_prefix(negative ? 1 : 0);
        const std::string_view integer = split_digits(text);
        if (integer.empty()) {
            return std::nullopt;
        }
        std::string_view fraction;
        if (!text.empty() && text[0] == '.') {
            text.remove_prefix(1);
            fraction = split_digits(text);
            if (fraction.empty()) {
                return std::nullopt;
            }
        }
        const std::optional<std::int64_t> raw_exp = parse_exp(text);
        if (!raw_exp) {
            return std::nullopt;
        }

        const std::size_t int_start = (std::min)(integer.find_first_not_of('0'), integer.size());
        const std::size_t frac_last = fraction.find_last_not_of('0');
        const std::size_t frac_end = frac_last == std::string_view::npos ? 0 : frac_last + 1;

        std::string_view head;
        std::string_view tail;
        std::int64_t shift = 0;
        if (int_start < integer.size()) {
            if (frac_end > 0) {
                head = integer.substr(int_start);
                tail = fraction.substr(0, frac_end);
                shift = -clamp_shift(frac_end);
            } else {
                const std::size_t int_last = integer.find_last_not_of('0');
                const std::size_t int_end =
                    int_last == std::string_view::npos ? int_start : int_last + 1;
                head = integer.substr(int_start, int_end - int_start);
                shift = clamp_shift(integer.size() - int_end);
            }
        } else if (frac_end > 0) {
            const std::size_t frac_start =
                (std::min)(fraction.substr(0, frac_end).find_first_not_of('0'), frac_end);
            head = fraction.substr(frac_start, frac_end - frac_start);
            shift = -clamp_shift(frac_end);
        } else {
            return Decimal{.negative = negative, .digits = {}, .exp = 0};
        }

        const std::size_t total_len = head.size() + tail.size();
        std::string digits;
        std::int64_t extra_exp = 0;
        if (total_len <= max_digits) {
            digits.reserve(total_len);
            digits.append(head);
            digits.append(tail);
        } else {
            digits.reserve(max_digits + 1);
            const std::size_t take_head = (std::min)(head.size(), max_digits);
            digits.append(head.substr(0, take_head));
            const std::size_t take_tail = max_digits - take_head;
            digits.append(tail.substr(0, take_tail));
            digits.push_back('1');
            extra_exp = clamp_shift(total_len - (max_digits + 1));
        }
        const std::int64_t exp = std::clamp(*raw_exp + shift + extra_exp, -max_exp, max_exp);
        return Decimal{.negative = negative, .digits = std::move(digits), .exp = exp};
    }

    /// Checks if the number is 0.
    bool is_zero() const noexcept {
        return digits.empty();
    }

    /// Gets the exponent of the first digit in scientific notation. (ex: 2 for `123`)
    std::int64_t sci_exp() const noexcept {
        return exp + static_cast<std::int64_t>(digits.size()) - 1;
    }

    /// Gets the text of the number, laid out like the text of an `f64` in JSON.
    ///
    /// # Note
    /// - A number with its first digit from `1e-5` to `1e15` has no exponent. (ex: `0.00125`)
    /// - A whole number of those ends with `.0`, and so does 0. (ex: `1200.0`)
    /// - Any other number has one digit before the point and an exponent. (ex: `1.5e+16`)
    std::string to_text() const {
        std::string text = negative ? "-" : "";
        if (is_zero()) {
            return text + "0.0";
        }
        const std::int64_t sci = sci_exp();
        if (sci >= -5 && sci <= 15) {
            if (exp >= 0) {
                text += digits;
                text.append(static_cast<std::size_t>(exp), '0');
                text += ".0";
            } else if (sci >= 0) {
                const auto point = static_cast<std::size_t>(sci) + 1;
                text += digits.substr(0, point);
                text += '.';
                text += digits.substr(point);
            } else {
                text += "0.";
                text.append(static_cast<std::size_t>(-sci - 1), '0');
                text += digits;
            }
        } else {
            text += digits[0];
            if (digits.size() > 1) {
                text += '.';
                text += digits.substr(1);
            }
            text += sci >= 0 ? "e+" : "e-";
            text += std::to_string(sci >= 0 ? sci : -sci);
        }
        return text;
    }

private:
    /// Splits the leading ASCII digits from the `text`. Gets them.
    static std::string_view split_digits(std::string_view& text) noexcept {
        std::size_t len = 0;
        while (len < text.size() && text[len] >= '0' && text[len] <= '9') {
            ++len;
        }
        std::string_view digits = text;
        digits.remove_suffix(text.size() - len);
        text.remove_prefix(len);
        return digits;
    }

    /// Clamps a non-negative size to [max_raw_exp].
    static constexpr std::int64_t clamp_shift(std::size_t value) noexcept {
        return value > static_cast<std::size_t>(max_raw_exp) ? max_raw_exp
                                                             : static_cast<std::int64_t>(value);
    }

    /// Parses the exponent in the `text`, which is empty when there is none.
    static std::optional<std::int64_t> parse_exp(std::string_view text) noexcept {
        if (text.empty()) {
            return 0;
        }
        if (text[0] != 'e' && text[0] != 'E') {
            return std::nullopt;
        }
        text.remove_prefix(1);
        const bool negative = !text.empty() && text[0] == '-';
        if (!text.empty() && (text[0] == '-' || text[0] == '+')) {
            text.remove_prefix(1);
        }
        const std::string_view digits = split_digits(text);
        if (digits.empty() || !text.empty()) {
            return std::nullopt;
        }
        std::int64_t exp = 0;
        for (const char digit : digits) {
            exp = (std::min)(exp * 10 + (digit - '0'), max_raw_exp);
        }
        return negative ? -exp : exp;
    }
};

} // namespace proto_packet::detail
