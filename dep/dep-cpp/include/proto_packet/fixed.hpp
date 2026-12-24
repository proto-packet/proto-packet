#pragma once

#include <algorithm>
#include <charconv>
#include <compare>
#include <cstdint>
#include <optional>
#include <string>
#include <string_view>
#include <system_error>
#include <type_traits>

#include <proto_packet/detail/text.hpp>
#include <proto_packet/types.hpp>

namespace proto_packet {

/// A `fixed<P, S>`, a decimal of `P` digits with `S` after the point.
///
/// # Note
/// - It is the scaled integer `n`, which is `n / 10^S` and has at most `P` digits.
/// - The integer is an `i64` when `P` is at most 18, and an `i128` up to 38.
/// - It is ordered by number.
template <std::uint32_t P, std::uint32_t S>
class Fixed {
    static_assert(P >= 1 && P <= 38, "the precision `P` is out of range");
    static_assert(S <= P, "the scale `S` is more than the precision `P`");

public:
    /// The scaled integer.
    using Scaled = std::conditional_t<(P <= 18), std::int64_t, i128>;

    /// The largest scaled integer, which is `P` nines.
    static constexpr Scaled max_scaled = [] {
        Scaled value = 1;
        for (std::uint32_t i = 0; i < P; ++i) {
            value *= 10;
        }
        return value - 1;
    }();

    /// Creates the decimal 0.
    constexpr Fixed() noexcept = default;

    /// Checks if the `scaled` integer has at most `P` digits.
    static constexpr bool is_valid_scaled(Scaled scaled) noexcept {
        return scaled >= -max_scaled && scaled <= max_scaled;
    }

    /// Creates the decimal `scaled / 10^S`.
    ///
    /// Returns `std::nullopt` when the `scaled` integer has more than `P` digits.
    static constexpr std::optional<Fixed> from_scaled(Scaled scaled) noexcept {
        if (!is_valid_scaled(scaled)) {
            return std::nullopt;
        }
        Fixed value;
        value.scaled_ = scaled;
        return value;
    }

    /// Parses the decimal `text`, which has no more digits after the point than `S`.
    ///
    /// # Note
    /// - The text is an optional `-`, digits, and then an optional `.` and digits.
    /// - Nothing is rounded, so text with more digits after the point is rejected.
    static constexpr std::optional<Fixed> from_text(std::string_view text) noexcept {
        const bool negative = !text.empty() && text[0] == '-';
        text.remove_prefix(negative ? 1 : 0);
        const std::size_t point = (std::min)(text.find('.'), text.size());
        std::string_view integer = text;
        integer.remove_suffix(text.size() - point);
        std::string_view fraction = text;
        fraction.remove_prefix((std::min)(point + 1, text.size()));
        if (integer.empty() || (point != text.size() && fraction.empty()) || fraction.size() > S) {
            return std::nullopt;
        }
        Scaled scaled = 0;
        const auto add = [&scaled](Scaled digit) {
            if (scaled > (max_scaled - digit) / 10) {
                return false;
            }
            scaled = scaled * 10 + digit;
            return true;
        };
        for (const std::string_view part : {integer, fraction}) {
            for (const char c : part) {
                if (c < '0' || c > '9' || !add(c - '0')) {
                    return std::nullopt;
                }
            }
        }
        for (std::size_t i = fraction.size(); i < S; ++i) {
            if (!add(0)) {
                return std::nullopt;
            }
        }
        return from_scaled(negative ? -scaled : scaled);
    }

    /// Gets the scaled integer, which is the decimal times `10^S`.
    constexpr Scaled scaled() const noexcept {
        return scaled_;
    }

    /// Gets the `f64` nearest to the decimal.
    double to_f64() const {
        const std::string text = to_text();
        double value = 0;
        static_cast<void>(std::from_chars(text.data(), text.data() + text.size(), value));
        return value;
    }

    /// Gets the text of the decimal, with exactly `S` digits after the point. (ex: `-0.05`)
    ///
    /// # Note
    /// - There is one `0` before the point when the decimal is less than 1.
    /// - A decimal without a scale has no point. (ex: `12`)
    std::string to_text() const {
        std::string digits;
        const auto magnitude = static_cast<u128>(scaled_ < 0 ? -static_cast<i128>(scaled_)
                                                             : static_cast<i128>(scaled_));
        detail::write_u128(digits, magnitude);
        if (digits.size() < S + 1) {
            digits.insert(0, S + 1 - digits.size(), '0');
        }
        std::string text = scaled_ < 0 ? "-" : "";
        text += std::string_view(digits).substr(0, digits.size() - S);
        if constexpr (S > 0) {
            text += '.';
            text += std::string_view(digits).substr(digits.size() - S);
        }
        return text;
    }

    friend constexpr bool operator==(const Fixed& a, const Fixed& b) noexcept = default;

    friend constexpr std::strong_ordering operator<=>(const Fixed& a, const Fixed& b) noexcept {
        if (a.scaled_ < b.scaled_) {
            return std::strong_ordering::less;
        }
        return b.scaled_ < a.scaled_ ? std::strong_ordering::greater : std::strong_ordering::equal;
    }

private:
    Scaled scaled_ = 0;
};

} // namespace proto_packet
