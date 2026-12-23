#pragma once

#include <cstddef>
#include <cstdint>
#include <string_view>
#include <type_traits>

#include <proto_packet/detail/bytes.hpp>
#include <proto_packet/detail/deprecated.hpp>
#include <proto_packet/error.hpp>
#include <proto_packet/json.hpp>

PROTO_PACKET_ALLOW_DEPRECATED_BEGIN

namespace proto_packet::codec {

/// The most levels a value nests: a struct, a message or a variant is a level.
inline constexpr int max_levels = 64;

/// The largest value of a `u32`, which is the most bytes of a variable-size value.
inline constexpr std::size_t max_size = 0xFFFFFFFF;

/// The size of an end in an end list.
inline constexpr std::size_t end_size = 4;

/// The traits of a codec that aren't true for most types.
///
/// # Note
/// - A codec has the `Value` it encodes, and the static functions:
///   - `measure(value, len, levels)` adds the length of the `value` to `len`, and checks it.
///   - `write(value, out)` writes the checked `value` to `out`, and returns the end of it.
///   - `read(bytes, value, levels)` reads the `value` from exactly the `bytes`.
///   - `read_fixed(p, value, levels)` reads the `value` of a fixed-size type at `p`.
///   - `write_json(out, value)` and `read_json(in, value, levels)` write and read its JSON.
///   - `write_key(out, value)` and `read_key(text, value)` write and read a JSON key, if it is
///     text.
/// - A codec that doesn't take the levels has these functions without them. (see `with_levels`)
struct Traits {
    /// Checks if every value has the same size, which can be 0.
    static constexpr bool is_fixed = false;

    /// The size of a fixed-size value.
    static constexpr std::size_t size = 0;

    /// Checks if the type is `bool`, which is a bit in a struct, an array, a list or a map.
    static constexpr bool is_bool = false;

    /// Checks if a value is never zeros or no bytes, so an absent one can be. (ex: an enum)
    static constexpr bool is_never_zero = false;

    /// Checks if the type is an option.
    static constexpr bool is_optional = false;

    /// Checks if the type is `u8`, so its arrays and lists are base-64 in JSON.
    static constexpr bool is_byte = false;

    /// Checks if a value is a JSON key as text, so a map of it is a JSON object.
    static constexpr bool is_text_key = false;

    /// Checks if the values are ordered by their encoded bytes. (ex: a message)
    static constexpr bool is_ordered_by_bytes = false;

    /// Checks if the functions take the levels left for a value.
    ///
    /// # Note
    /// - A struct, a message or a variant whose values can't run out of levels doesn't take them.
    /// - Where a type that counts levels holds one, its most levels are checked once instead.
    static constexpr bool takes_levels = true;

    /// The most levels of a value of a type that doesn't take them, counting itself.
    static constexpr int most_levels = 0;
};

/// The traits of a fixed-size type of `N` bytes.
template <std::size_t N>
struct FixedTraits : Traits {
    static constexpr bool is_fixed = true;
    static constexpr std::size_t size = N;
};

/// The traits of a message, which is ordered by its encoded bytes.
struct MessageTraits : Traits {
    static constexpr bool is_ordered_by_bytes = true;
};

/// The traits of a variant, which is never no bytes, and is ordered by its encoded bytes.
struct VariantTraits : Traits {
    static constexpr bool is_never_zero = true;
    static constexpr bool is_ordered_by_bytes = true;
};

/// Checks that the codec `C` of a dependency's type stores its values the expected way.
template <typename C>
constexpr bool is_stored_as(bool is_fixed, std::size_t size, bool takes_levels, int most_levels,
                            bool is_never_zero, bool is_ordered_by_bytes, bool is_enum) noexcept {
    return C::is_fixed == is_fixed && C::size == size && C::takes_levels == takes_levels &&
           C::most_levels == most_levels && C::is_never_zero == is_never_zero &&
           C::is_ordered_by_bytes == is_ordered_by_bytes &&
           std::is_enum_v<typename C::Value> == is_enum;
}

/// Checks that a value of a struct, a message or a variant has a level left. Gets the rest.
inline Error enter_level(int& levels) noexcept {
    if (levels <= 0) {
        return Error::NestedTooDeep;
    }
    --levels;
    return Error::None;
}

/// Checks that the `levels` left fit each value of the codec `C`, which doesn't take them.
template <typename C>
constexpr Error check_levels(int levels) noexcept {
    return C::most_levels > levels ? Error::NestedTooDeep : Error::None;
}

/// Calls a function of the codec `C` with `call(levels...)`, which has the `levels` left.
///
/// # Note
/// - A codec that doesn't take the levels is called without them.
/// - Its most levels are checked instead.
template <typename C, typename F>
Error with_levels(int levels, const F& call) {
    if constexpr (C::takes_levels) {
        return call(levels);
    } else {
        if (const Error error = check_levels<C>(levels); error != Error::None) {
            return error;
        }
        return call();
    }
}

/// Adds the length of the `value` of the codec `C` to `len`, with the `levels` left for it.
///
/// # Note
/// - The `value` is a value of the codec, or a builder of one.
template <typename C, typename V>
Error measure_value(const V& value, std::size_t& len, int levels = max_levels) {
    return with_levels<C>(levels, [&](auto... left) {
        return C::measure(value, len, left...);
    });
}

/// Reads the `value` of the codec `C` from exactly the `bytes`, with the `levels` left for it.
template <typename C>
Error read_value(Bytes bytes, typename C::Value& value, int levels = max_levels) {
    return with_levels<C>(levels, [&](auto... left) {
        return C::read(bytes, value, left...);
    });
}

/// Reads the `value` of the fixed-size codec `C` at `p`, with the `levels` left for it.
template <typename C>
Error read_fixed_value(const std::uint8_t* p, typename C::Value& value, int levels = max_levels) {
    return with_levels<C>(levels, [&](auto... left) {
        return C::read_fixed(p, value, left...);
    });
}

/// Reads the JSON `value` of the codec `C`, with the `levels` left for it.
template <typename C>
Error read_json_value(JsonReader& in, typename C::Value& value, int levels = max_levels) {
    return with_levels<C>(levels, [&](auto... left) {
        return C::read_json(in, value, left...);
    });
}

/// Reads the value of the fixed-size codec `C` from exactly the `bytes`.
template <typename C>
Error read_exact(Bytes bytes, typename C::Value& value, int levels = max_levels) {
    if (bytes.size() < C::size) {
        return Error::TooShort;
    }
    if (bytes.size() > C::size) {
        return Error::TooLong;
    }
    return read_fixed_value<C>(bytes.data(), value, levels);
}

/// Checks that the `len` of a variable-size value is at most `u32::MAX` bytes.
inline Error check_size(std::size_t len) noexcept {
    return len <= max_size ? Error::None : Error::TooLarge;
}

/// Reads the `count` entries of an end list at the start of the `bytes`, with `entry(i, bytes)`.
///
/// # Note
/// - An end list has an end for each entry but the last, which ends at the end of the `bytes`.
/// - An end is where its entry ends, from the start of the end list.
template <typename F>
Error read_entries(Bytes bytes, std::size_t count, F&& entry) {
    if (count == 0) {
        return bytes.empty() ? Error::None : Error::TooLong;
    }
    if (count - 1 > bytes.size() / end_size) {
        return Error::TooShort;
    }
    const std::size_t ends = end_size * (count - 1);
    std::size_t start = ends;
    for (std::size_t i = 0; i < count; ++i) {
        const std::size_t end =
            i + 1 < count ? detail::load_u32(bytes.data() + end_size * i) : bytes.size();
        if (end < start || end > bytes.size()) {
            return Error::InvalidEnd;
        }
        if (const Error error = entry(i, bytes.subspan(start, end - start)); error != Error::None) {
            return error;
        }
        start = end;
    }
    return Error::None;
}

/// A writer of entries after an end list, which sets each end as its entry is written.
class EntryWriter {
public:
    /// Creates a writer of `count` entries, with the end list at `out`.
    EntryWriter(std::uint8_t* out, std::size_t count) noexcept
        : ends_(out), count_(count), out_(count == 0 ? out : out + end_size * (count - 1)) {}

    /// Gets where the next entry is written.
    std::uint8_t* out() const noexcept {
        return out_;
    }

    /// Ends the entry that was written up to `end`. Returns the end.
    std::uint8_t* end(std::uint8_t* end) noexcept {
        if (index_ + 1 < count_) {
            detail::store_size(ends_ + end_size * index_, static_cast<std::size_t>(end - ends_));
        }
        ++index_;
        out_ = end;
        return end;
    }

private:
    std::uint8_t* ends_;
    std::size_t count_;
    std::uint8_t* out_;
    std::size_t index_ = 0;
};

} // namespace proto_packet::codec

PROTO_PACKET_ALLOW_DEPRECATED_END
