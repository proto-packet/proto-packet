#pragma once

#include <bit>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <span>
#include <string_view>

#include <proto_packet/types.hpp>

namespace proto_packet {

/// The bytes of an encoded value.
using Bytes = std::span<const std::uint8_t>;

} // namespace proto_packet

namespace proto_packet::detail {

/// The tag of the constructor of a view of bytes that are already checked.
///
/// # Note
/// - It is for the runtime and the generated code, which only view bytes they checked.
struct Trusted {
    explicit Trusted() = default;
};

/// The tag of the constructor of a view of bytes that are already checked.
inline constexpr Trusted trusted{};

/// Gets the part of the `text` from the `start` with at most `len` chars, which never throws.
///
/// # Note
/// - It is empty when the `start` is past the end.
constexpr std::string_view slice(std::string_view text, std::size_t start,
                                 std::size_t len = std::string_view::npos) noexcept {
    if (start >= text.size()) {
        return {};
    }
    const std::size_t rest = text.size() - start;
    return {text.data() + start, len < rest ? len : rest};
}

/// Loads the little-endian unsigned integer of the type `T` at `p`.
template <typename T>
T load(const std::uint8_t* p) noexcept {
    if constexpr (std::endian::native == std::endian::little) {
        T value;
        std::memcpy(&value, p, sizeof(T));
        return value;
    } else {
        T value = 0;
        for (std::size_t i = sizeof(T); i != 0; --i) {
            value = static_cast<T>(value << 8) | static_cast<T>(p[i - 1]);
        }
        return value;
    }
}

/// Stores the unsigned integer `value` at `p`, little-endian. Returns the end of it.
template <typename T>
std::uint8_t* store(std::uint8_t* p, T value) noexcept {
    if constexpr (std::endian::native == std::endian::little) {
        std::memcpy(p, &value, sizeof(T));
    } else {
        for (std::size_t i = 0; i < sizeof(T); ++i) {
            p[i] = static_cast<std::uint8_t>(value >> (8 * i));
        }
    }
    return p + sizeof(T);
}

/// Loads the `u16` at `p`.
inline std::uint16_t load_u16(const std::uint8_t* p) noexcept {
    return load<std::uint16_t>(p);
}

/// Loads the `u32` at `p`.
inline std::uint32_t load_u32(const std::uint8_t* p) noexcept {
    return load<std::uint32_t>(p);
}

/// Loads the `u64` at `p`.
inline std::uint64_t load_u64(const std::uint8_t* p) noexcept {
    return load<std::uint64_t>(p);
}

/// Stores the `u16` `value` at `p`. Returns the end of it.
inline std::uint8_t* store_u16(std::uint8_t* p, std::uint16_t value) noexcept {
    return store(p, value);
}

/// Stores the `u32` `value` at `p`. Returns the end of it.
inline std::uint8_t* store_u32(std::uint8_t* p, std::uint32_t value) noexcept {
    return store(p, value);
}

/// Stores the `u64` `value` at `p`. Returns the end of it.
inline std::uint8_t* store_u64(std::uint8_t* p, std::uint64_t value) noexcept {
    return store(p, value);
}

/// Stores the `size`, which fits a `u32`, at `p`. Returns the end of it.
inline std::uint8_t* store_size(std::uint8_t* p, std::size_t size) noexcept {
    return store(p, static_cast<std::uint32_t>(size));
}

/// Checks if the `n` bytes at `p` are all 0.
inline bool is_zeros(const std::uint8_t* p, std::size_t n) noexcept {
    for (std::size_t i = 0; i < n; ++i) {
        if (p[i] != 0) {
            return false;
        }
    }
    return true;
}

/// Checks if the `n` bytes at `p` are well-formed UTF-8.
inline bool is_utf8(const std::uint8_t* p, std::size_t n) noexcept {
    std::size_t i = 0;
    while (i < n) {
        if (n - i >= 8) {
            if ((load_u64(p + i) & 0x8080808080808080U) == 0) {
                i += 8;
                continue;
            }
        }
        const std::uint8_t c = p[i];
        if (c < 0x80) {
            ++i;
            continue;
        }
        std::size_t count = 0;
        std::uint8_t low = 0x80;
        std::uint8_t high = 0xBF;
        if (c >= 0xC2 && c <= 0xDF) {
            count = 1;
        } else if (c >= 0xE0 && c <= 0xEF) {
            count = 2;
            low = c == 0xE0 ? 0xA0 : 0x80;
            high = c == 0xED ? 0x9F : 0xBF;
        } else if (c >= 0xF0 && c <= 0xF4) {
            count = 3;
            low = c == 0xF0 ? 0x90 : 0x80;
            high = c == 0xF4 ? 0x8F : 0xBF;
        } else {
            return false;
        }
        if (n - i <= count || p[i + 1] < low || p[i + 1] > high) {
            return false;
        }
        for (std::size_t k = 2; k <= count; ++k) {
            if ((p[i + k] & 0xC0) != 0x80) {
                return false;
            }
        }
        i += count + 1;
    }
    return true;
}

/// Checks if the `text` is well-formed UTF-8.
inline bool is_utf8(std::string_view text) noexcept {
    return is_utf8(reinterpret_cast<const std::uint8_t*>(text.data()), text.size());
}

/// Checks if the char `c` is a Unicode scalar value.
constexpr bool is_char(char32_t c) noexcept {
    return c < 0xD800 || (c >= 0xE000 && c <= 0x10FFFF);
}

} // namespace proto_packet::detail
