#pragma once

#include <bit>
#include <compare>
#include <concepts>
#include <cstdint>
#include <type_traits>
#include <utility>

namespace proto_packet {

class UInt128;

namespace detail {

/// Gets the product of `a` and `b`.
constexpr UInt128 mul_u128(UInt128 a, UInt128 b) noexcept;

/// Gets the quotient and the remainder of `a` divided by `b`, which isn't 0.
constexpr std::pair<UInt128, UInt128> div_rem_u128(UInt128 a, UInt128 b) noexcept;

} // namespace detail

/// A `u128`, as its two halves.
///
/// # Note
/// - It acts like a built-in unsigned integer, and wraps around.
/// - An integer converts to it, and it converts to an integer with a cast that keeps the low bits.
/// - Its bytes are those of a built-in `u128`, so it is little-endian on a little-endian machine.
class UInt128 {
public:
    /// Creates the integer 0.
    constexpr UInt128() noexcept = default;

    /// Creates the integer of the `value`, which is sign-extended like a built-in conversion.
    template <std::integral T>
    constexpr UInt128(T value) noexcept // NOLINT(google-explicit-constructor)
        : low_(static_cast<std::uint64_t>(value)) {
        if constexpr (std::is_signed_v<T>) {
            high_ = value < 0 ? ~std::uint64_t{0} : 0;
        }
    }

    /// Creates the integer of its `high` and `low` halves.
    static constexpr UInt128 from_halves(std::uint64_t high, std::uint64_t low) noexcept {
        UInt128 value;
        value.low_ = low;
        value.high_ = high;
        return value;
    }

    /// Gets the low 64 bits.
    constexpr std::uint64_t low() const noexcept {
        return low_;
    }

    /// Gets the high 64 bits.
    constexpr std::uint64_t high() const noexcept {
        return high_;
    }

    /// Gets the low bits of the integer as the integer `T`, or if it isn't 0 as a `bool`.
    template <std::integral T>
    explicit constexpr operator T() const noexcept {
        if constexpr (std::is_same_v<T, bool>) {
            return (low_ | high_) != 0;
        } else {
            return static_cast<T>(low_);
        }
    }

    friend constexpr UInt128 operator+(UInt128 a, UInt128 b) noexcept {
        const std::uint64_t low = a.low_ + b.low_;
        return from_halves(a.high_ + b.high_ + static_cast<std::uint64_t>(low < a.low_), low);
    }

    friend constexpr UInt128 operator-(UInt128 a, UInt128 b) noexcept {
        return from_halves(a.high_ - b.high_ - static_cast<std::uint64_t>(a.low_ < b.low_),
                           a.low_ - b.low_);
    }

    friend constexpr UInt128 operator*(UInt128 a, UInt128 b) noexcept {
        return detail::mul_u128(a, b);
    }

    friend constexpr UInt128 operator/(UInt128 a, UInt128 b) noexcept {
        return detail::div_rem_u128(a, b).first;
    }

    friend constexpr UInt128 operator%(UInt128 a, UInt128 b) noexcept {
        return detail::div_rem_u128(a, b).second;
    }

    friend constexpr UInt128 operator&(UInt128 a, UInt128 b) noexcept {
        return from_halves(a.high_ & b.high_, a.low_ & b.low_);
    }

    friend constexpr UInt128 operator|(UInt128 a, UInt128 b) noexcept {
        return from_halves(a.high_ | b.high_, a.low_ | b.low_);
    }

    friend constexpr UInt128 operator^(UInt128 a, UInt128 b) noexcept {
        return from_halves(a.high_ ^ b.high_, a.low_ ^ b.low_);
    }

    friend constexpr UInt128 operator~(UInt128 a) noexcept {
        return from_halves(~a.high_, ~a.low_);
    }

    /// Shifts `a` left by `n` bits, of which only the low 7 count.
    template <std::integral N>
    friend constexpr UInt128 operator<<(UInt128 a, N n) noexcept {
        const auto shift = static_cast<unsigned>(n) & 127U;
        if (shift == 0) {
            return a;
        }
        if (shift >= 64) {
            return from_halves(a.low_ << (shift - 64), 0);
        }
        return from_halves(a.high_ << shift | a.low_ >> (64 - shift), a.low_ << shift);
    }

    /// Shifts `a` right by `n` bits, of which only the low 7 count.
    template <std::integral N>
    friend constexpr UInt128 operator>>(UInt128 a, N n) noexcept {
        const auto shift = static_cast<unsigned>(n) & 127U;
        if (shift == 0) {
            return a;
        }
        if (shift >= 64) {
            return from_halves(0, a.high_ >> (shift - 64));
        }
        return from_halves(a.high_ >> shift, a.low_ >> shift | a.high_ << (64 - shift));
    }

    constexpr UInt128& operator+=(UInt128 other) noexcept {
        return *this = *this + other;
    }

    constexpr UInt128& operator-=(UInt128 other) noexcept {
        return *this = *this - other;
    }

    constexpr UInt128& operator*=(UInt128 other) noexcept {
        return *this = *this * other;
    }

    constexpr UInt128& operator/=(UInt128 other) noexcept {
        return *this = *this / other;
    }

    constexpr UInt128& operator%=(UInt128 other) noexcept {
        return *this = *this % other;
    }

    constexpr UInt128& operator&=(UInt128 other) noexcept {
        return *this = *this & other;
    }

    constexpr UInt128& operator|=(UInt128 other) noexcept {
        return *this = *this | other;
    }

    constexpr UInt128& operator^=(UInt128 other) noexcept {
        return *this = *this ^ other;
    }

    template <std::integral N>
    constexpr UInt128& operator<<=(N n) noexcept {
        return *this = *this << n;
    }

    template <std::integral N>
    constexpr UInt128& operator>>=(N n) noexcept {
        return *this = *this >> n;
    }

    friend constexpr bool operator==(UInt128 a, UInt128 b) noexcept = default;

    friend constexpr std::strong_ordering operator<=>(UInt128 a, UInt128 b) noexcept {
        return a.high_ != b.high_ ? a.high_ <=> b.high_ : a.low_ <=> b.low_;
    }

private:
    std::uint64_t low_ = 0;
    std::uint64_t high_ = 0;
};

/// An `i128`, as its two's complement bits.
///
/// # Note
/// - It acts like a built-in signed integer, but wraps around instead of overflowing.
/// - It converts to and from a `UInt128` with a cast that keeps the bits.
/// - Division rounds toward 0, and a remainder has the sign of the dividend.
class Int128 {
public:
    /// Creates the integer 0.
    constexpr Int128() noexcept = default;

    /// Creates the integer of the `value`.
    template <std::integral T>
    constexpr Int128(T value) noexcept // NOLINT(google-explicit-constructor)
        : bits_(value) {}

    /// Creates the integer of the two's complement `bits`.
    explicit constexpr Int128(UInt128 bits) noexcept
        : bits_(bits) {}

    /// Gets the two's complement bits.
    explicit constexpr operator UInt128() const noexcept {
        return bits_;
    }

    /// Gets the low bits of the integer as the integer `T`, or if it isn't 0 as a `bool`.
    template <std::integral T>
    explicit constexpr operator T() const noexcept {
        return static_cast<T>(bits_);
    }

    friend constexpr Int128 operator+(Int128 a, Int128 b) noexcept {
        return Int128(a.bits_ + b.bits_);
    }

    friend constexpr Int128 operator-(Int128 a, Int128 b) noexcept {
        return Int128(a.bits_ - b.bits_);
    }

    friend constexpr Int128 operator-(Int128 a) noexcept {
        return Int128(UInt128() - a.bits_);
    }

    friend constexpr Int128 operator*(Int128 a, Int128 b) noexcept {
        return Int128(a.bits_ * b.bits_);
    }

    friend constexpr Int128 operator/(Int128 a, Int128 b) noexcept {
        const UInt128 quotient = detail::div_rem_u128(a.magnitude(), b.magnitude()).first;
        return a.is_negative() != b.is_negative() ? -Int128(quotient) : Int128(quotient);
    }

    friend constexpr Int128 operator%(Int128 a, Int128 b) noexcept {
        const UInt128 rest = detail::div_rem_u128(a.magnitude(), b.magnitude()).second;
        return a.is_negative() ? -Int128(rest) : Int128(rest);
    }

    friend constexpr Int128 operator&(Int128 a, Int128 b) noexcept {
        return Int128(a.bits_ & b.bits_);
    }

    friend constexpr Int128 operator|(Int128 a, Int128 b) noexcept {
        return Int128(a.bits_ | b.bits_);
    }

    friend constexpr Int128 operator^(Int128 a, Int128 b) noexcept {
        return Int128(a.bits_ ^ b.bits_);
    }

    friend constexpr Int128 operator~(Int128 a) noexcept {
        return Int128(~a.bits_);
    }

    /// Shifts `a` left by `n` bits, of which only the low 7 count.
    template <std::integral N>
    friend constexpr Int128 operator<<(Int128 a, N n) noexcept {
        return Int128(a.bits_ << n);
    }

    /// Shifts `a` right by `n` bits, of which only the low 7 count, and copies the sign bit in.
    template <std::integral N>
    friend constexpr Int128 operator>>(Int128 a, N n) noexcept {
        const UInt128 shifted = a.bits_ >> n;
        const auto shift = static_cast<unsigned>(n) & 127U;
        if (!a.is_negative() || shift == 0) {
            return Int128(shifted);
        }
        return Int128(shifted | ~(~UInt128() >> shift));
    }

    constexpr Int128& operator+=(Int128 other) noexcept {
        return *this = *this + other;
    }

    constexpr Int128& operator-=(Int128 other) noexcept {
        return *this = *this - other;
    }

    constexpr Int128& operator*=(Int128 other) noexcept {
        return *this = *this * other;
    }

    constexpr Int128& operator/=(Int128 other) noexcept {
        return *this = *this / other;
    }

    constexpr Int128& operator%=(Int128 other) noexcept {
        return *this = *this % other;
    }

    constexpr Int128& operator&=(Int128 other) noexcept {
        return *this = *this & other;
    }

    constexpr Int128& operator|=(Int128 other) noexcept {
        return *this = *this | other;
    }

    constexpr Int128& operator^=(Int128 other) noexcept {
        return *this = *this ^ other;
    }

    template <std::integral N>
    constexpr Int128& operator<<=(N n) noexcept {
        return *this = *this << n;
    }

    template <std::integral N>
    constexpr Int128& operator>>=(N n) noexcept {
        return *this = *this >> n;
    }

    friend constexpr bool operator==(Int128 a, Int128 b) noexcept = default;

    friend constexpr std::strong_ordering operator<=>(Int128 a, Int128 b) noexcept {
        if (a.bits_.high() != b.bits_.high()) {
            return static_cast<std::int64_t>(a.bits_.high()) <=>
                   static_cast<std::int64_t>(b.bits_.high());
        }
        return a.bits_.low() <=> b.bits_.low();
    }

private:
    /// Checks if the integer is less than 0.
    constexpr bool is_negative() const noexcept {
        return (bits_.high() >> 63) != 0;
    }

    /// Gets the magnitude, which is `2^127` for the smallest integer.
    constexpr UInt128 magnitude() const noexcept {
        return is_negative() ? UInt128() - bits_ : bits_;
    }

    UInt128 bits_;
};

/// A `u128`.
using u128 = UInt128;

/// An `i128`.
using i128 = Int128;

} // namespace proto_packet

namespace proto_packet::detail {

/// Gets the number of bits up to the highest 1 bit of the `value`, which is 0 for 0.
constexpr int bit_width(UInt128 value) noexcept {
    if (value.high() != 0) {
        return 64 + std::bit_width(value.high());
    }
    return std::bit_width(value.low());
}

/// Gets the quotient and the remainder of `a` divided by `b`, which is from 1 to `2^32 - 1`.
///
/// # Note
/// - It divides the 32-bit digits of `a` from the highest, each with the remainder before it.
/// - It is faster than the division of `unsigned __int128`, which is a call. (ex: for text)
constexpr std::pair<UInt128, UInt128> div_rem_u32(UInt128 a, std::uint64_t b) noexcept {
    std::uint64_t rest = 0;
    std::uint64_t high = 0;
    std::uint64_t low = 0;
    for (int shift = 96; shift >= 0; shift -= 32) {
        const std::uint64_t digit = static_cast<std::uint64_t>(a >> shift) & 0xFFFFFFFF;
        const std::uint64_t current = rest << 32 | digit;
        const std::uint64_t quotient = current / b;
        rest = current % b;
        if (shift >= 64) {
            high = high << 32 | quotient;
        } else {
            low = low << 32 | quotient;
        }
    }
    return {UInt128::from_halves(high, low), rest};
}

/// Gets the quotient and the remainder of `a` divided by `b`, which is more than `2^32 - 1`.
constexpr std::pair<UInt128, UInt128> div_rem_wide(UInt128 a, UInt128 b) noexcept;

constexpr std::pair<UInt128, UInt128> div_rem_u128(UInt128 a, UInt128 b) noexcept {
    if (b.high() == 0) {
        if (a.high() == 0) {
            return {a.low() / b.low(), a.low() % b.low()};
        }
        if (b.low() <= 0xFFFFFFFF) {
            return div_rem_u32(a, b.low());
        }
    }
    return div_rem_wide(a, b);
}

// The math of a `UInt128` that the compiler can do itself, unless `PROTO_PACKET_PORTABLE_INT128` is defined.
// - Clang and GCC have `unsigned __int128` on 64-bit machines, and MSVC doesn't.
#if defined(__SIZEOF_INT128__) && !defined(PROTO_PACKET_PORTABLE_INT128)

/// The `u128` of the compiler.
__extension__ using NativeU128 = unsigned __int128;

/// Gets the `value` as the `u128` of the compiler.
constexpr NativeU128 to_native(UInt128 value) noexcept {
    return static_cast<NativeU128>(value.high()) << 64 | value.low();
}

/// Gets the `u128` of the compiler `value` as a `UInt128`.
constexpr UInt128 from_native(NativeU128 value) noexcept {
    return UInt128::from_halves(static_cast<std::uint64_t>(value >> 64),
                                static_cast<std::uint64_t>(value));
}

constexpr UInt128 mul_u128(UInt128 a, UInt128 b) noexcept {
    return from_native(to_native(a) * to_native(b));
}

constexpr std::pair<UInt128, UInt128> div_rem_wide(UInt128 a, UInt128 b) noexcept {
    return {from_native(to_native(a) / to_native(b)), from_native(to_native(a) % to_native(b))};
}

#else

/// Gets the product of `a` and `b`, from the products of their 32-bit halves.
constexpr UInt128 mul_u64(std::uint64_t a, std::uint64_t b) noexcept {
    constexpr std::uint64_t mask = 0xFFFFFFFF;
    const std::uint64_t low_low = (a & mask) * (b & mask);
    const std::uint64_t low_high = (a & mask) * (b >> 32);
    const std::uint64_t high_low = (a >> 32) * (b & mask);
    const std::uint64_t high_high = (a >> 32) * (b >> 32);
    const std::uint64_t middle = (low_low >> 32) + (low_high & mask) + (high_low & mask);
    return UInt128::from_halves(high_high + (low_high >> 32) + (high_low >> 32) + (middle >> 32),
                                middle << 32 | (low_low & mask));
}

constexpr UInt128 mul_u128(UInt128 a, UInt128 b) noexcept {
    const UInt128 low = mul_u64(a.low(), b.low());
    return UInt128::from_halves(low.high() + a.low() * b.high() + a.high() * b.low(), low.low());
}

/// Gets the quotient and the remainder of `a` divided by `b`, with a long division of one bit at a
/// time.
constexpr std::pair<UInt128, UInt128> div_rem_wide(UInt128 a, UInt128 b) noexcept {
    if (a < b) {
        return {0, a};
    }
    const int shift = bit_width(a) - bit_width(b);
    UInt128 divisor = b << shift;
    UInt128 quotient;
    UInt128 rest = a;
    for (int bit = shift; bit >= 0; --bit) {
        quotient <<= 1;
        if (rest >= divisor) {
            rest -= divisor;
            quotient |= 1;
        }
        divisor >>= 1;
    }
    return {quotient, rest};
}

#endif

} // namespace proto_packet::detail
