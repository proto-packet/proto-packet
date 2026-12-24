#pragma once

#include <algorithm>
#include <array>
#include <bit>
#include <charconv>
#include <cmath>
#include <compare>
#include <cstdint>
#include <limits>
#include <optional>
#include <string>
#include <string_view>
#include <system_error>
#include <utility>

#include <proto_packet/detail/big_uint.hpp>
#include <proto_packet/detail/text.hpp>
#include <proto_packet/types.hpp>

namespace proto_packet::detail {

/// Gets `10` to the power of `exp`, which is at most 38.
constexpr u128 pow10(int exp) noexcept {
    u128 value = 1;
    for (int i = 0; i < exp; ++i) {
        value *= 10;
    }
    return value;
}

/// A float that is kept as its IEEE 754 bits, `B`, with one NaN and no -0.0.
///
/// # Note
/// - It is the base of the float type `T`, which has the constants `exp_mask` and `nan_bits`.
/// - It is ordered by number, with the NaN last, and equal by its bits.
template <typename T, typename B>
class BitsFloat {
public:
    /// The bits.
    using Bits = B;

    /// The sign bit.
    static constexpr B sign_bit = B{1} << (8 * sizeof(B) - 1);

    /// Gets the one NaN.
    static constexpr T nan() noexcept {
        return of(T::nan_bits);
    }

    /// Gets positive infinity.
    static constexpr T infinity() noexcept {
        return of(T::exp_mask);
    }

    /// Gets negative infinity.
    static constexpr T neg_infinity() noexcept {
        return of(T::exp_mask | sign_bit);
    }

    /// Checks if the `bits` are a value. `-0.0` and any NaN but the one NaN are not.
    static constexpr bool is_valid_bits(B bits) noexcept {
        return is_nan_bits(bits) ? bits == T::nan_bits : bits != sign_bit;
    }

    /// Creates the float with the `bits`.
    ///
    /// Returns `std::nullopt` when the `bits` are `-0.0` or a NaN that isn't the one NaN.
    static constexpr std::optional<T> from_bits(B bits) noexcept {
        if (!is_valid_bits(bits)) {
            return std::nullopt;
        }
        return of(bits);
    }

    /// Creates the float with the `bits`, as the one NaN if they are any NaN, and `0.0` for `-0.0`.
    static constexpr T from_bits_normalized(B bits) noexcept {
        if (is_nan_bits(bits)) {
            return nan();
        }
        return of(bits == sign_bit ? B{0} : bits);
    }

    /// Gets the bits.
    constexpr B to_bits() const noexcept {
        return bits_;
    }

    /// Checks if the float is the NaN.
    constexpr bool is_nan() const noexcept {
        return bits_ == T::nan_bits;
    }

    /// Checks if the float is neither infinite nor the NaN.
    constexpr bool is_finite() const noexcept {
        return (bits_ & T::exp_mask) != T::exp_mask;
    }

    /// Checks if the float is less than 0.
    constexpr bool is_sign_negative() const noexcept {
        return (bits_ & sign_bit) != 0;
    }

    friend constexpr bool operator==(const BitsFloat& a, const BitsFloat& b) noexcept = default;

    friend constexpr std::strong_ordering operator<=>(const BitsFloat& a,
                                                      const BitsFloat& b) noexcept {
        const B x = a.order_key();
        const B y = b.order_key();
        if (x < y) {
            return std::strong_ordering::less;
        }
        return y < x ? std::strong_ordering::greater : std::strong_ordering::equal;
    }

protected:
    /// The bits of the fraction, below the exponent.
    static constexpr B fraction_mask() noexcept {
        return static_cast<B>(~sign_bit & ~T::exp_mask);
    }

private:
    friend T;

    /// Creates the float `0.0`.
    constexpr BitsFloat() noexcept = default;

    /// Creates the float with the `bits`, which are a value.
    static constexpr T of(B bits) noexcept {
        T value;
        static_cast<BitsFloat&>(value).bits_ = bits;
        return value;
    }

    /// Checks if the `bits` are any NaN.
    static constexpr bool is_nan_bits(B bits) noexcept {
        return static_cast<B>(bits & ~sign_bit) > T::exp_mask;
    }

    /// Gets the key whose order is the order of the float.
    ///
    /// # Note
    /// - The bits of a negative float are flipped, and a positive float gets its sign bit.
    constexpr B order_key() const noexcept {
        return is_sign_negative() ? static_cast<B>(~bits_) : static_cast<B>(bits_ | sign_bit);
    }

    B bits_ = 0;
};

} // namespace proto_packet::detail

namespace proto_packet {

/// An `f16`, kept as its IEEE 754 bits.
///
/// # Note
/// - C++20 has no 16-bit float, so the math is done as an `f64`.
class Float16 : public detail::BitsFloat<Float16, std::uint16_t> {
public:
    /// The bits of the exponent.
    static constexpr Bits exp_mask = 0x7C00;

    /// The bits of the one NaN.
    static constexpr Bits nan_bits = 0x7E00;

    /// Creates the float `0.0`.
    constexpr Float16() noexcept = default;

    /// Creates the float nearest to the `value`, with ties to even.
    ///
    /// # Note
    /// - A value past the largest float is infinite, and any NaN is the NaN.
    static Float16 from_f64(double value) noexcept {
        if (std::isnan(value)) {
            return nan();
        }
        const auto bits = std::bit_cast<std::uint64_t>(value);
        const auto sign = static_cast<Bits>(bits >> 63 << 15);
        const auto exp = static_cast<int>(bits >> 52 & 0x7FF);
        if (exp == 0x7FF) {
            return from_bits_normalized(static_cast<Bits>(sign | exp_mask));
        }
        if (exp == 0) {
            return {};
        }
        const std::uint64_t significand =
            (bits & ((std::uint64_t{1} << 52) - 1)) | std::uint64_t{1} << 52;
        return from_bits_normalized(
            static_cast<Bits>(sign | round_magnitude(exp - 1023, significand)));
    }

    /// Creates the float nearest to the `value`, with ties to even.
    static Float16 from_f32(float value) noexcept {
        return from_f64(static_cast<double>(value));
    }

    /// Gets the value as an `f64`, which is exact.
    double to_f64() const noexcept {
        const int exp = (to_bits() & exp_mask) >> fraction_bits;
        const auto fraction = static_cast<std::uint64_t>(to_bits() & fraction_mask());
        double magnitude = 0;
        if (exp == 0x1F) {
            magnitude = fraction == 0 ? std::numeric_limits<double>::infinity()
                                      : std::numeric_limits<double>::quiet_NaN();
        } else if (exp == 0) {
            magnitude = static_cast<double>(fraction) * 0x1p-24;
        } else {
            const int biased_exp = exp - bias + 1023;
            const auto biased = static_cast<std::uint64_t>(biased_exp);
            magnitude = std::bit_cast<double>(biased << 52 | fraction << (52 - fraction_bits));
        }
        return is_sign_negative() ? -magnitude : magnitude;
    }

    /// Gets the value as an `f32`, which is exact.
    float to_f32() const noexcept {
        return static_cast<float>(to_f64());
    }

    /// Gets the shortest `f64` that rounds back to the float. (ex: `0.1`)
    ///
    /// # Note
    /// - It is the value of the shortest decimal text of the float, as an `f64`.
    double to_shortest_f64() const noexcept {
        const double value = to_f64();
        if (!std::isfinite(value) || value == 0) {
            return value;
        }
        const Bits bits = to_bits();
        const int exp = static_cast<int>((bits & exp_mask) >> fraction_bits);
        const std::uint64_t frac = bits & 0x3FFU;
        const std::uint64_t sig = exp == 0 ? frac : ((std::uint64_t{1} << fraction_bits) | frac);
        const int bit_exp = exp == 0 ? -24 : (exp - bias - fraction_bits);
        const bool is_even = (sig & 1U) == 0;
        const bool asymmetric = sig == (std::uint64_t{1} << fraction_bits) && bit_exp > -24;

        std::uint64_t r_val = asymmetric ? (sig << 2) : (sig << 1);
        std::uint64_t d_lo = 1;
        std::uint64_t d_hi = asymmetric ? 2 : 1;
        const int common_exp = asymmetric ? (bit_exp - 2) : (bit_exp - 1);
        std::uint64_t s = 1;
        if (common_exp >= 0) {
            r_val <<= static_cast<unsigned>(common_exp);
            d_lo <<= static_cast<unsigned>(common_exp);
            d_hi <<= static_cast<unsigned>(common_exp);
        } else {
            s <<= static_cast<unsigned>(-common_exp);
        }

        int k = 0;
        std::uint64_t hi = r_val + d_hi;
        while (hi > 10 * s || (is_even && hi == 10 * s)) {
            s *= 10;
            ++k;
        }
        while (hi < s || (!is_even && hi == s)) {
            r_val *= 10;
            d_lo *= 10;
            d_hi *= 10;
            hi = r_val + d_hi;
            --k;
        }

        std::uint64_t digits = 0;
        while (true) {
            const std::uint64_t digit = r_val / s;
            r_val %= s;
            const bool low_ok = is_even ? r_val <= d_lo : r_val < d_lo;
            const bool high_ok = is_even ? r_val + d_hi >= s : r_val + d_hi > s;
            if (!low_ok && !high_ok) {
                digits = digits * 10 + digit;
                r_val *= 10;
                d_lo *= 10;
                d_hi *= 10;
                --k;
            } else if (low_ok && !high_ok) {
                digits = digits * 10 + digit;
                break;
            } else if (!low_ok) {
                digits = digits * 10 + digit + 1;
                break;
            } else {
                const std::uint64_t two_r = r_val * 2;
                std::uint64_t chosen = digit;
                if (two_r > s) {
                    chosen = digit + 1;
                } else if (two_r == s) {
                    chosen = digit + (digit & 1U);
                }
                digits = digits * 10 + chosen;
                break;
            }
        }
        const double mag = k >= 0 ? static_cast<double>(digits) * pow10_f64(static_cast<unsigned>(k))
                                  : static_cast<double>(digits) / pow10_f64(static_cast<unsigned>(-k));
        return is_sign_negative() ? -mag : mag;
    }

private:
    /// Computes `10.0^exp` by repeated squaring.
    static double pow10_f64(unsigned exp) noexcept {
        double result = 1.0;
        double base = 10.0;
        while (exp > 0) {
            if ((exp & 1U) != 0) {
                result *= base;
            }
            exp >>= 1;
            if (exp > 0) {
                base *= base;
            }
        }
        return result;
    }
    /// The number of fraction bits.
    static constexpr int fraction_bits = 10;

    /// The exponent bias.
    static constexpr int bias = 15;

    /// Gets the bits of the magnitude of `significand * 2^(exp - 52)`, rounded with ties to even.
    ///
    /// # Note
    /// - The `significand` has its 53rd bit set.
    /// - A subnormal float is a multiple of `2^-24`, and a normal one of `2^(exp - 10)`.
    static Bits round_magnitude(int exp, std::uint64_t significand) noexcept {
        if (exp > bias) {
            return exp_mask;
        }
        const int min_exp = 1 - bias;
        const int shift = exp >= min_exp ? 42 : 28 - exp;
        if (shift > 53) {
            return 0;
        }
        const std::uint64_t quotient = significand >> shift;
        const std::uint64_t rest = significand & ((std::uint64_t{1} << shift) - 1);
        const std::uint64_t half = std::uint64_t{1} << (shift - 1);
        const bool is_up = rest > half || (rest == half && (quotient & 1) == 1);
        const std::uint64_t exp_bits =
            exp >= min_exp ? static_cast<std::uint64_t>(exp - min_exp) << fraction_bits : 0;
        return static_cast<Bits>(exp_bits + quotient + (is_up ? 1U : 0U));
    }
};

/// An `f128`, kept as its IEEE 754 bits.
///
/// # Note
/// - There is no portable 128-bit float, so it converts to and from an `f64` and its exact text.
/// - The text math is exact, with integers of any size, so it is slow but never wrong.
class Float128 : public detail::BitsFloat<Float128, u128> {
public:
    /// The bits of the exponent.
    static constexpr Bits exp_mask = static_cast<u128>(0x7FFF) << 112;

    /// The bits of the one NaN.
    static constexpr Bits nan_bits = static_cast<u128>(0x7FFF8) << 108;

    /// Creates the float `0.0`.
    constexpr Float128() noexcept = default;

    /// Creates the float of the `value`, which is exact.
    ///
    /// # Note
    /// - Any NaN is the NaN, and `-0.0` is `0.0`.
    static Float128 from_f64(double value) noexcept {
        const auto bits = std::bit_cast<std::uint64_t>(value);
        const u128 sign = static_cast<u128>(bits >> 63) << 127;
        const auto exp = static_cast<int>(bits >> 52 & 0x7FF);
        const std::uint64_t fraction = bits & ((std::uint64_t{1} << 52) - 1);
        u128 magnitude = 0;
        if (exp == 0x7FF) {
            magnitude = exp_mask | fraction;
        } else if (exp == 0) {
            if (fraction != 0) {
                const int top = std::bit_width(fraction) - 1;
                const int biased_exp = top - 1074 + bias;
                const auto biased = static_cast<u128>(biased_exp);
                const u128 shifted = static_cast<u128>(fraction) << (fraction_bits - top);
                magnitude = biased << fraction_bits | (shifted & fraction_mask());
            }
        } else {
            const int biased_exp = exp - 1023 + bias;
            const auto biased = static_cast<u128>(biased_exp);
            magnitude = biased << fraction_bits | static_cast<u128>(fraction) << 60;
        }
        return from_bits_normalized(sign | magnitude);
    }

    /// Creates the float of the `value`, which is exact.
    static Float128 from_f32(float value) noexcept {
        return from_f64(static_cast<double>(value));
    }

    /// Gets the `f64` nearest to the float, with ties to even.
    ///
    /// # Note
    /// - A float past the largest `f64` is infinite.
    double to_f64() const noexcept {
        if (is_nan()) {
            return std::numeric_limits<double>::quiet_NaN();
        }
        const std::uint64_t sign = static_cast<std::uint64_t>(is_sign_negative()) << 63;
        std::uint64_t magnitude = 0x7FF0000000000000;
        if (is_finite()) {
            const Parts parts = this->parts();
            magnitude = round_to_f64(parts.significand, parts.bit_exp);
        }
        return std::bit_cast<double>(sign | magnitude);
    }

    /// Gets the text of the float, its shortest decimal that is read back as the float.
    ///
    /// # Note
    /// - A finite float is laid out like the text of an `f64` in JSON. (ex: `0.1`, `1.5e+300`)
    /// - The NaN is `NaN`, and infinities are `Infinity` and `-Infinity`.
    std::string to_text() const {
        if (is_nan()) {
            return "NaN";
        }
        if (!is_finite()) {
            return is_sign_negative() ? "-Infinity" : "Infinity";
        }
        return shortest().to_text();
    }

    /// Parses the `text` of a float.
    ///
    /// # Note
    /// - The text is a decimal number, `NaN`, `Infinity` or `-Infinity`. (ex: `-1.25e-3`)
    /// - The float is the nearest to the number, with ties to even.
    /// - A number past the largest float is infinite.
    /// - A number with more than 1000 significant digits is rejected.
    static std::optional<Float128> from_text(std::string_view text) {
        if (text == "NaN") {
            return nan();
        }
        if (text == "Infinity") {
            return infinity();
        }
        if (text == "-Infinity") {
            return neg_infinity();
        }
        const std::optional<detail::Decimal> decimal = detail::Decimal::parse(text);
        if (!decimal) {
            return std::nullopt;
        }
        return from_decimal(*decimal);
    }

private:
    /// The number of fraction bits.
    static constexpr int fraction_bits = 112;

    /// The exponent bias.
    static constexpr int bias = 16383;

    /// The exponent of the lowest bit of a subnormal float. (`2^-16494`)
    static constexpr int min_bit_exp = 1 - bias - fraction_bits;

    /// The most significant digits any float needs to be read back as itself.
    static constexpr int max_digits = 36;

    /// The largest exponent of the first digit of a finite float.
    static constexpr std::int64_t max_sci_exp = 4932;

    /// The exponent of the first digit below which a float is 0. (half of `2^-16494` is `3e-4966`)
    static constexpr std::int64_t min_sci_exp = -4967;

    /// The integer significand and the exponent of its lowest bit, of a finite float.
    struct Parts {
        u128 significand;
        int bit_exp;
    };

    /// Gets the parts of the finite float, which is `significand * 2^bit_exp` without its sign.
    Parts parts() const noexcept {
        const auto exp = static_cast<int>((to_bits() & exp_mask) >> fraction_bits);
        const u128 fraction = to_bits() & fraction_mask();
        if (exp == 0) {
            return {.significand = fraction, .bit_exp = min_bit_exp};
        }
        return {.significand = fraction | static_cast<u128>(1) << fraction_bits,
                .bit_exp = exp - 1 + min_bit_exp};
    }

    /// Gets the bits of the `f64` magnitude nearest to `significand * 2^bit_exp`.
    static std::uint64_t round_to_f64(u128 significand, int bit_exp) noexcept {
        if (significand == 0) {
            return 0;
        }
        const int exp = detail::bit_width(significand) - 1 + bit_exp;
        if (exp > 1023) {
            return 0x7FF0000000000000;
        }
        const int low_exp = (std::max)(exp - 52, -1074);
        const int shift = low_exp - bit_exp;
        if (shift <= 0) {
            return f64_bits(low_exp, static_cast<std::uint64_t>(significand << -shift));
        }
        if (shift > 128) {
            return 0;
        }
        const u128 quotient = shift == 128 ? 0 : significand >> shift;
        const u128 rest = significand & (~static_cast<u128>(0) >> (128 - shift));
        const u128 half = static_cast<u128>(1) << (shift - 1);
        const bool is_up = rest > half || (rest == half && (quotient & 1) == 1);
        return f64_bits(low_exp, static_cast<std::uint64_t>(quotient) + (is_up ? 1U : 0U));
    }

    /// Gets the bits of the `f64` of `significand * 2^low_exp`.
    ///
    /// # Note
    /// - The `significand` is less than `2^53`, or is `2^53` from rounding up.
    /// - A normal `significand` has its 53rd bit, which adds 1 to the exponent bits.
    static std::uint64_t f64_bits(int low_exp, std::uint64_t significand) noexcept {
        const std::uint64_t exp_bits =
            significand >> 52 != 0 ? static_cast<std::uint64_t>(low_exp + 1074) << 52 : 0;
        return exp_bits + significand;
    }

    /// Gets the shortest decimal of the finite float.
    detail::Decimal shortest() const {
        const Parts parts = this->parts();
        if (parts.significand == 0) {
            return {};
        }
        const bool is_even = (parts.significand & 1) == 0;
        const bool asymmetric =
            parts.significand == (static_cast<u128>(1) << fraction_bits) &&
            parts.bit_exp > min_bit_exp;
        const u128 val_num = asymmetric ? (parts.significand << 2) : (parts.significand << 1);
        const u128 d_lo_num = 1;
        const u128 d_hi_num = asymmetric ? 2 : 1;
        const int common_exp = asymmetric ? (parts.bit_exp - 2) : (parts.bit_exp - 1);

        const u128 hi_num = val_num + d_hi_num;
        const auto top_hi = static_cast<double>(detail::bit_width(hi_num) - 1 + common_exp);
        auto k = static_cast<std::int64_t>(std::floor(top_hi * 0.30102999566398119521));

        detail::BigUint r_val = detail::BigUint::from_u128(val_num);
        detail::BigUint d_lo = detail::BigUint::from_u128(d_lo_num);
        detail::BigUint d_hi = detail::BigUint::from_u128(d_hi_num);
        detail::BigUint s = detail::BigUint::from_u128(1);
        if (common_exp >= 0) {
            r_val.shl(common_exp);
            d_lo.shl(common_exp);
            d_hi.shl(common_exp);
        } else {
            s.shl(-common_exp);
        }
        if (k >= 0) {
            s.mul_pow10(k);
        } else {
            r_val.mul_pow10(-k);
            d_lo.mul_pow10(-k);
            d_hi.mul_pow10(-k);
        }

        while (true) {
            detail::BigUint hi = r_val;
            hi.add_assign(d_hi);
            detail::BigUint ten_s = s;
            ten_s.mul_add_small(10, 0);
            if (hi > ten_s || (is_even && hi == ten_s)) {
                s = std::move(ten_s);
                ++k;
            } else if (hi < s || (!is_even && hi == s)) {
                r_val.mul_add_small(10, 0);
                d_lo.mul_add_small(10, 0);
                d_hi.mul_add_small(10, 0);
                --k;
            } else {
                break;
            }
        }

        std::string digits;
        digits.reserve(max_digits);
        while (true) {
            const auto digit = static_cast<unsigned>(r_val.div_rem(s));
            const bool low_ok = is_even ? r_val <= d_lo : r_val < d_lo;
            detail::BigUint hi_rem = r_val;
            hi_rem.add_assign(d_hi);
            const bool high_ok = is_even ? hi_rem >= s : hi_rem > s;
            if (!low_ok && !high_ok) {
                digits.push_back(static_cast<char>('0' + digit));
                r_val.mul_add_small(10, 0);
                d_lo.mul_add_small(10, 0);
                d_hi.mul_add_small(10, 0);
                --k;
            } else if (low_ok && !high_ok) {
                digits.push_back(static_cast<char>('0' + digit));
                break;
            } else if (!low_ok) {
                digits.push_back(static_cast<char>('0' + digit + 1));
                break;
            } else {
                r_val.shl(1);
                const std::strong_ordering order = r_val <=> s;
                unsigned chosen = digit;
                if (order > 0) {
                    chosen = digit + 1;
                } else if (order == 0) {
                    chosen = digit + (digit & 1U);
                }
                digits.push_back(static_cast<char>('0' + chosen));
                break;
            }
        }
        return detail::Decimal::of(is_sign_negative(), digits, k);
    }

    /// Checks if the `quotient` with the remainder `rest` of a division by `den` rounds up.
    ///
    /// # Note
    /// - A tie rounds to the even quotient.
    static bool is_round_up(detail::BigUint rest, const detail::BigUint& den, u128 quotient) {
        rest.shl(1);
        const std::strong_ordering order = rest <=> den;
        return order > 0 || (order == 0 && (quotient & 1) == 1);
    }

    /// Gets the float nearest to the `decimal`, with ties to even.
    static Float128 from_decimal(const detail::Decimal& decimal) {
        const u128 sign = static_cast<u128>(decimal.negative) << 127;
        u128 magnitude = 0;
        if (!decimal.is_zero() && decimal.sci_exp() > max_sci_exp) {
            magnitude = exp_mask;
        } else if (!decimal.is_zero() && decimal.sci_exp() >= min_sci_exp) {
            magnitude = nearest_magnitude(decimal);
        }
        return from_bits_normalized(sign | magnitude);
    }

    /// Gets the bits of the magnitude nearest to the `decimal`, which is in the range of a float.
    static u128 nearest_magnitude(const detail::Decimal& decimal) {
        detail::BigUint num = detail::BigUint::from_digits(decimal.digits);
        detail::BigUint den = detail::BigUint::from_u128(1);
        if (decimal.exp >= 0) {
            num.mul_pow10(decimal.exp);
        } else {
            den.mul_pow10(-decimal.exp);
        }
        std::int64_t bit_exp = num.bit_len() - den.bit_len() - fraction_bits;
        while (true) {
            bit_exp = std::max<std::int64_t>(bit_exp, min_bit_exp);
            detail::BigUint rest = num;
            detail::BigUint shifted = den;
            if (bit_exp >= 0) {
                shifted.shl(bit_exp);
            } else {
                rest.shl(-bit_exp);
            }
            u128 quotient = rest.div_rem(shifted);
            if ((quotient >> (fraction_bits + 1)) != 0) {
                ++bit_exp;
            } else if ((quotient >> fraction_bits) == 0 && bit_exp > min_bit_exp) {
                --bit_exp;
            } else {
                quotient += static_cast<u128>(is_round_up(std::move(rest), shifted, quotient));
                return magnitude_bits(quotient, bit_exp);
            }
        }
    }

    /// Gets the bits of the magnitude `significand * 2^bit_exp`.
    ///
    /// # Note
    /// - The `significand` is less than `2^113`, or is `2^113` from rounding up.
    /// - A normal `significand` has its 113th bit, which adds 1 to the exponent bits.
    static u128 magnitude_bits(u128 significand, std::int64_t bit_exp) noexcept {
        const std::int64_t exp = (significand >> fraction_bits) != 0 ? bit_exp - min_bit_exp : 0;
        const u128 bits = (static_cast<u128>(exp) << fraction_bits) + significand;
        return (std::min)(bits, exp_mask);
    }
};

} // namespace proto_packet
