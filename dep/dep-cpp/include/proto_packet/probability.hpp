#pragma once

#include <algorithm>
#include <cmath>
#include <compare>
#include <cstdint>
#include <limits>

namespace proto_packet {

/// A probability from 0 to 1, which is `bits / max` for the unsigned integer `B`.
///
/// # Note
/// - Every bit pattern is a probability, and 0 and 1 are exact.
/// - It is ordered by its bits.
template <typename B>
class Probability {
public:
    /// The bits.
    using Bits = B;

    /// The bits of the probability 1.
    static constexpr B max = (std::numeric_limits<B>::max)();

    /// Creates the probability 0.
    constexpr Probability() noexcept = default;

    /// Gets the probability 0.
    static constexpr Probability zero() noexcept {
        return {};
    }

    /// Gets the probability 1.
    static constexpr Probability one() noexcept {
        return from_bits(max);
    }

    /// Creates the probability of the `bits`, which is `bits / max`.
    static constexpr Probability from_bits(B bits) noexcept {
        Probability value;
        value.bits_ = bits;
        return value;
    }

    /// Creates the probability nearest to the `value`.
    ///
    /// # Note
    /// - The `value` is clamped to 0 and 1, and NaN is 0.
    /// - A tie rounds away from 0.
    static Probability from_f64(double value) noexcept {
        const double clamped = std::isnan(value) ? 0.0 : std::clamp(value, 0.0, 1.0);
        return from_bits(static_cast<B>(std::round(clamped * static_cast<double>(max))));
    }

    /// Gets the bits, which are `probability * max`.
    constexpr B to_bits() const noexcept {
        return bits_;
    }

    /// Gets the probability as the `f64` nearest to `bits / max`, which is read back as it.
    double to_f64() const noexcept {
        return static_cast<double>(bits_) / static_cast<double>(max);
    }

    friend constexpr bool operator==(const Probability& a, const Probability& b) noexcept = default;

    friend constexpr std::strong_ordering operator<=>(const Probability& a,
                                                      const Probability& b) noexcept = default;

private:
    B bits_ = 0;
};

/// A `p8`, a probability of 8 bits.
using Probability8 = Probability<std::uint8_t>;

/// A `p16`, a probability of 16 bits.
using Probability16 = Probability<std::uint16_t>;

/// A `p32`, a probability of 32 bits.
using Probability32 = Probability<std::uint32_t>;

} // namespace proto_packet
