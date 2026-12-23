#pragma once

#include <algorithm>
#include <array>
#include <compare>
#include <concepts>
#include <cstddef>
#include <cstdint>
#include <optional>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>

#include <proto_packet/detail/big_uint.hpp>
#include <proto_packet/detail/bytes.hpp>
#include <proto_packet/error.hpp>
#include <proto_packet/result.hpp>
#include <proto_packet/types.hpp>

namespace proto_packet {

class BigInt;

/// A view of an encoded `bigint`, its fewest little-endian two's complement bytes.
///
/// # Note
/// - So 0 has no bytes, and the last byte is only `0x00` or `0xFF` when it holds the sign.
/// - The bytes of each integer are one encoding, so equal integers have equal bytes.
/// - It is ordered by number.
/// - A default view is 0.
class BigIntRef {
public:
    /// Creates a view of 0.
    constexpr BigIntRef() noexcept = default;

    /// Creates a view of the bytes of the `value`.
    BigIntRef(const BigInt& value) noexcept;

    /// Creates a view of the checked `bytes`.
    constexpr BigIntRef(detail::Trusted, Bytes bytes) noexcept
        : bytes_(bytes) {}

    /// Checks if the `bytes` are the fewest bytes of their integer.
    ///
    /// # Note
    /// - A last byte of `0x00` is only needed after a byte whose high bit is set.
    /// - A last byte of `0xFF` is only needed after a byte whose high bit isn't set.
    /// - A lone `0x00` is 0, which has no bytes.
    static constexpr bool is_minimal(Bytes bytes) noexcept {
        if (bytes.empty()) {
            return true;
        }
        const std::uint8_t last = bytes.back();
        if (bytes.size() == 1) {
            return last != 0;
        }
        return !is_extra_sign(bytes[bytes.size() - 2], last);
    }

    /// Checks the `bytes` of a `bigint`, which are its fewest bytes.
    static constexpr Error validate(Bytes bytes) noexcept {
        return is_minimal(bytes) ? Error::None : Error::InvalidBigInt;
    }

    /// Creates a view of the `bytes` of a `bigint`.
    ///
    /// # Errors
    /// - The `bytes` aren't the fewest bytes of their integer.
    static Result<BigIntRef> from_bytes(Bytes bytes) noexcept {
        if (const Error error = validate(bytes); error != Error::None) {
            return error;
        }
        return BigIntRef(detail::trusted, bytes);
    }

    /// Checks if the `last` byte only repeats the sign of the byte `before` it.
    static constexpr bool is_extra_sign(std::uint8_t before, std::uint8_t last) noexcept {
        return (last == 0x00 && (before & 0x80) == 0) || (last == 0xFF && (before & 0x80) != 0);
    }

    /// Gets the encoded bytes.
    constexpr Bytes bytes() const noexcept {
        return bytes_;
    }

    /// Checks if the integer is less than 0.
    constexpr bool is_negative() const noexcept {
        return !bytes_.empty() && (bytes_.back() & 0x80) != 0;
    }

    /// Checks if the integer is 0.
    constexpr bool is_zero() const noexcept {
        return bytes_.empty();
    }

    /// Gets the integer as an `i128`, if it fits.
    std::optional<i128> to_i128() const noexcept {
        if (bytes_.size() > 16) {
            return std::nullopt;
        }
        std::array<std::uint8_t, 16> bytes{};
        bytes.fill(static_cast<std::uint8_t>(is_negative() ? 0xFF : 0x00));
        std::ranges::copy(bytes_, bytes.begin());
        return static_cast<i128>(detail::load<u128>(bytes.data()));
    }

    /// Gets the integer as a `u128`, if it fits.
    std::optional<u128> to_u128() const noexcept {
        Bytes magnitude = bytes_;
        if (!magnitude.empty() && magnitude.back() == 0) {
            magnitude = magnitude.first(magnitude.size() - 1);
        }
        if (is_negative() || magnitude.size() > 16) {
            return std::nullopt;
        }
        std::array<std::uint8_t, 16> bytes{};
        std::ranges::copy(magnitude, bytes.begin());
        return detail::load<u128>(bytes.data());
    }

    /// Gets the integer as an `i64`, if it fits.
    std::optional<std::int64_t> to_i64() const noexcept {
        const std::optional<i128> value = to_i128();
        if (!value || *value < INT64_MIN || *value > INT64_MAX) {
            return std::nullopt;
        }
        return static_cast<std::int64_t>(*value);
    }

    /// Gets the integer as a `u64`, if it fits.
    std::optional<std::uint64_t> to_u64() const noexcept {
        const std::optional<u128> value = to_u128();
        if (!value || *value > UINT64_MAX) {
            return std::nullopt;
        }
        return static_cast<std::uint64_t>(*value);
    }

    /// Gets the decimal text of the integer. (ex: `-129`)
    std::string to_text() const {
        std::string text = is_negative() ? "-" : "";
        text += magnitude().to_digits();
        return text;
    }

    /// Gets the magnitude of the integer.
    detail::BigUint magnitude() const {
        if (!is_negative()) {
            return detail::BigUint::from_le_bytes(bytes_.data(), bytes_.size());
        }
        std::vector<std::uint8_t> bytes(bytes_.begin(), bytes_.end());
        bool carry = true;
        for (std::uint8_t& byte : bytes) {
            byte = static_cast<std::uint8_t>(~byte + (carry ? 1 : 0));
            carry = carry && byte == 0;
        }
        return detail::BigUint::from_le_bytes(bytes.data(), bytes.size());
    }

    /// Decodes the integer.
    BigInt decode() const;

    friend bool operator==(BigIntRef a, BigIntRef b) noexcept {
        return std::ranges::equal(a.bytes_, b.bytes_);
    }

    friend std::strong_ordering operator<=>(BigIntRef a, BigIntRef b) noexcept {
        const bool negative = a.is_negative();
        if (negative != b.is_negative()) {
            return negative ? std::strong_ordering::less : std::strong_ordering::greater;
        }
        if (a.bytes_.size() != b.bytes_.size()) {
            const std::strong_ordering len = a.bytes_.size() <=> b.bytes_.size();
            return negative ? 0 <=> len : len;
        }
        return std::lexicographical_compare_three_way(a.bytes_.rbegin(), a.bytes_.rend(),
                                                      b.bytes_.rbegin(), b.bytes_.rend());
    }

private:
    Bytes bytes_;
};

/// A `bigint`, a signed integer of any size.
///
/// # Note
/// - It is kept as its encoding, its fewest little-endian two's complement bytes.
/// - So 0 has no bytes, and it is viewed as a [BigIntRef] as it is.
/// - It is ordered by number.
class BigInt {
public:
    /// Creates the integer 0.
    BigInt() = default;

    /// Creates the integer of the `value`.
    template <std::integral T>
        requires(!std::is_same_v<T, bool>)
    explicit BigInt(T value)
        : BigInt(widen(value)) {}

    /// Creates the integer of the `value`.
    explicit BigInt(i128 value) {
        std::array<std::uint8_t, 16> bytes{};
        detail::store(bytes.data(), static_cast<u128>(value));
        *this = from_signed_bytes(bytes);
    }

    /// Creates the integer of the `value`.
    explicit BigInt(u128 value) {
        std::array<std::uint8_t, 17> bytes{};
        detail::store(bytes.data(), value);
        *this = from_signed_bytes(bytes);
    }

    /// Creates the integer of its checked encoded `bytes`.
    BigInt(detail::Trusted, std::vector<std::uint8_t> bytes) noexcept
        : bytes_(std::move(bytes)) {}

    /// Creates the integer of the little-endian two's complement `bytes`.
    ///
    /// # Note
    /// - The `bytes` can have more than the fewest bytes, which are removed.
    static BigInt from_signed_bytes(Bytes bytes) {
        while (bytes.size() >= 2 &&
               BigIntRef::is_extra_sign(bytes[bytes.size() - 2], bytes.back())) {
            bytes = bytes.first(bytes.size() - 1);
        }
        if (bytes.size() == 1 && bytes[0] == 0) {
            bytes = {};
        }
        return {detail::trusted, std::vector<std::uint8_t>(bytes.begin(), bytes.end())};
    }

    /// Creates the integer of its encoded `bytes`.
    ///
    /// # Errors
    /// - The `bytes` aren't the fewest bytes of their integer.
    static Result<BigInt> from_bytes(std::vector<std::uint8_t> bytes) {
        if (const Error error = BigIntRef::validate(bytes); error != Error::None) {
            return error;
        }
        return BigInt(detail::trusted, std::move(bytes));
    }

    /// Creates the integer of the `magnitude` and the sign.
    static BigInt from_magnitude(bool negative, const detail::BigUint& magnitude) {
        std::vector<std::uint8_t> bytes = magnitude.to_le_bytes();
        bytes.push_back(0);
        if (negative) {
            bool carry = true;
            for (std::uint8_t& byte : bytes) {
                byte = static_cast<std::uint8_t>(~byte + (carry ? 1 : 0));
                carry = carry && byte == 0;
            }
        }
        return from_signed_bytes(bytes);
    }

    /// Parses the decimal `text` of an integer. (ex: `-123`)
    ///
    /// # Note
    /// - The text is an optional `-` and digits.
    static std::optional<BigInt> from_text(std::string_view text) {
        const bool negative = !text.empty() && text[0] == '-';
        text.remove_prefix(negative ? 1 : 0);
        if (text.empty() || text.find_first_not_of("0123456789") != std::string_view::npos) {
            return std::nullopt;
        }
        return from_magnitude(negative, detail::BigUint::from_digits(text));
    }

    /// Gets the encoded bytes.
    Bytes bytes() const noexcept {
        return bytes_;
    }

    /// Gets the view of the integer.
    BigIntRef as_ref() const noexcept {
        return *this;
    }

    /// Checks if the integer is less than 0.
    bool is_negative() const noexcept {
        return as_ref().is_negative();
    }

    /// Checks if the integer is 0.
    bool is_zero() const noexcept {
        return bytes_.empty();
    }

    /// Gets the integer as an `i128`, if it fits.
    std::optional<i128> to_i128() const noexcept {
        return as_ref().to_i128();
    }

    /// Gets the integer as a `u128`, if it fits.
    std::optional<u128> to_u128() const noexcept {
        return as_ref().to_u128();
    }

    /// Gets the integer as an `i64`, if it fits.
    std::optional<std::int64_t> to_i64() const noexcept {
        return as_ref().to_i64();
    }

    /// Gets the integer as a `u64`, if it fits.
    std::optional<std::uint64_t> to_u64() const noexcept {
        return as_ref().to_u64();
    }

    /// Gets the decimal text of the integer. (ex: `-129`)
    std::string to_text() const {
        return as_ref().to_text();
    }

    friend bool operator==(const BigInt& a, const BigInt& b) noexcept = default;

    friend std::strong_ordering operator<=>(const BigInt& a, const BigInt& b) noexcept {
        return a.as_ref() <=> b.as_ref();
    }

private:
    /// Gets the `value` as a 128-bit integer of its sign.
    template <typename T>
    static auto widen(T value) noexcept {
        if constexpr (std::is_signed_v<T>) {
            return static_cast<i128>(value);
        } else {
            return static_cast<u128>(value);
        }
    }

    std::vector<std::uint8_t> bytes_;
};

inline BigIntRef::BigIntRef(const BigInt& value) noexcept
    : bytes_(value.bytes()) {}

inline BigInt BigIntRef::decode() const {
    return {detail::trusted, std::vector<std::uint8_t>(bytes_.begin(), bytes_.end())};
}

} // namespace proto_packet
