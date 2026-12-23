#pragma once

#include <cstddef>
#include <cstdint>
#include <cstring>
#include <optional>
#include <span>
#include <utility>
#include <vector>

#include <proto_packet/build.hpp>
#include <proto_packet/codec/support.hpp>
#include <proto_packet/codec/traits.hpp>
#include <proto_packet/detail/bytes.hpp>
#include <proto_packet/error.hpp>
#include <proto_packet/refs.hpp>
#include <proto_packet/result.hpp>
#include <proto_packet/types.hpp>

namespace proto_packet::codec {

/// The levels left for the value of a field or a case, in a struct, a message or a variant.
inline constexpr int field_levels = max_levels - 1;

/// Creates the view `F` of the `bytes` of a value of the codec `C`, after checking them.
///
/// # Note
/// - The view is a ref of `Bytes`, or a mut of `std::span<std::uint8_t>`.
template <typename C, typename F, typename B>
Result<F> checked_view(B bytes) {
    if (const Error error = check_value<C>(bytes, max_levels); error != Error::None) {
        return error;
    }
    return F(detail::trusted, bytes);
}

/// Creates the buf `F` of the `bytes` of a value of the codec `C`, after checking them.
template <typename C, typename F>
Result<F> checked_buf(std::vector<std::uint8_t> bytes) {
    if (const Error error = check_value<C>(bytes, max_levels); error != Error::None) {
        return error;
    }
    return F(detail::trusted, std::move(bytes));
}

/// Creates the buf `F` of the encoded `source` of a value of the codec `C`. (see [measure_source])
template <typename C, typename F, typename S>
Result<F> encoded_buf(const S& source) {
    std::size_t len = 0;
    if (const Error error = measure_source<C>(source, len, max_levels); error != Error::None) {
        return error;
    }
    std::vector<std::uint8_t> bytes(len);
    write_source<C>(source, bytes.data());
    return F(detail::trusted, std::move(bytes));
}

/// Copies the checked `bytes` of a value to a buf `F`.
template <typename F>
F copied_buf(Bytes bytes) {
    return F(detail::trusted, std::vector<std::uint8_t>(bytes.begin(), bytes.end()));
}

/// Gets the fields of a message that its builder doesn't have, which are none.
inline const UnknownFields& no_unknown_fields() noexcept {
    static const UnknownFields fields;
    return fields;
}

/// Sets or clears the bits of the `mask` of the byte at the `offset` of the `bytes`, if it isn't 0.
inline void set_bits(std::span<std::uint8_t> bytes, std::size_t offset, unsigned mask,
                     bool is_set) noexcept {
    if (mask != 0) {
        bytes[offset] = static_cast<std::uint8_t>(is_set ? bytes[offset] | mask
                                                         : bytes[offset] & ~mask);
    }
}

/// Sets the fixed-size field at the `offset` of the `bytes` of a struct to the `source`.
///
/// # Note
/// - An optional field sets its presence bit: the bit of the `mask` of the byte at `bit_offset`.
/// - Nothing is written when it fails.
template <typename C, typename S>
Error set_fixed(std::span<std::uint8_t> bytes, std::size_t offset, const S& source,
                std::size_t bit_offset = 0, unsigned mask = 0) {
    std::size_t len = 0;
    if (const Error error = measure_source<C>(source, len, field_levels); error != Error::None) {
        return error;
    }
    write_source<C>(source, bytes.data() + offset);
    set_bits(bytes, bit_offset, mask, true);
    return Error::None;
}

/// Clears the optional fixed-size field of `size` bytes at the `offset` of the `bytes` of a struct.
///
/// # Note
/// - The field is zeros.
/// - The presence bit is cleared: the bit of the `mask` of the byte at `bit_offset`.
inline void clear_fixed(std::span<std::uint8_t> bytes, std::size_t offset, std::size_t size,
                        std::size_t bit_offset = 0, unsigned mask = 0) noexcept {
    if (size > 0) {
        std::memset(bytes.data() + offset, 0, size);
    }
    set_bits(bytes, bit_offset, mask, false);
}

/// Sets the `bool` field of a struct, which is the bit of the `mask` of the byte at the `offset`.
///
/// # Note
/// - An optional field sets its presence bit: the bit of the `presence` mask at `bit_offset`.
inline Error set_bit(std::span<std::uint8_t> bytes, std::size_t offset, unsigned mask, bool value,
                     std::size_t bit_offset = 0, unsigned presence = 0) noexcept {
    set_bits(bytes, offset, mask, value);
    set_bits(bytes, bit_offset, presence, true);
    return Error::None;
}

/// Clears the optional `bool` field of a struct: its bit and its presence bit.
inline void clear_bit(std::span<std::uint8_t> bytes, std::size_t offset, unsigned mask,
                      std::size_t bit_offset, unsigned presence) noexcept {
    set_bits(bytes, offset, mask, false);
    set_bits(bytes, bit_offset, presence, false);
}

/// Replaces the entry at the `index` of the `count` entries at the `offset` of a struct's `bytes`.
///
/// # Note
/// - The new entry is `len` bytes, which `write(out)` writes.
/// - The bytes are written again, so the new entry can be from views of the old bytes.
template <typename W>
Error splice_entry(std::vector<std::uint8_t>& bytes, std::size_t offset, std::size_t count,
                   std::size_t index, std::size_t len, const W& write) {
    const Bytes entries = Bytes(bytes).subspan(offset);
    const Bytes entry = entry_at(entries, count, index);
    const auto start = offset + static_cast<std::size_t>(entry.data() - entries.data());
    const std::size_t old = entry.size();
    if (len > max_size || bytes.size() - old > max_size - len) {
        return Error::TooLarge;
    }
    std::vector<std::uint8_t> out(bytes.size() - old + len);
    if (start > 0) {
        std::memcpy(out.data(), bytes.data(), start);
    }
    write(out.data() + start);
    const std::size_t rest = bytes.size() - start - old;
    if (rest > 0) {
        std::memcpy(out.data() + start + len, bytes.data() + start + old, rest);
    }
    for (std::size_t i = index; i + 1 < count; ++i) {
        std::uint8_t* const end = out.data() + offset + end_size * i;
        detail::store_size(end, detail::load_u32(end) + len - old);
    }
    bytes = std::move(out);
    return Error::None;
}

/// Sets the entry at the `index` of the `count` entries at the `offset` of the `bytes` of a struct.
///
/// # Note
/// - An optional field sets its presence bit: the bit of the `mask` of the byte at `bit_offset`.
/// - Nothing changes when it fails.
template <typename C, typename S>
Error set_entry(std::vector<std::uint8_t>& bytes, std::size_t offset, std::size_t count,
                std::size_t index, const S& source, std::size_t bit_offset = 0,
                unsigned mask = 0) {
    std::size_t len = 0;
    if (const Error error = measure_source<C>(source, len, field_levels); error != Error::None) {
        return error;
    }
    const Error error = splice_entry(bytes, offset, count, index, len, [&](std::uint8_t* out) {
        write_source<C>(source, out);
    });
    if (error == Error::None) {
        set_bits(bytes, bit_offset, mask, true);
    }
    return error;
}

/// Clears the optional entry at the `index` of the `count` entries at the `offset` of a struct.
///
/// # Note
/// - The entry is empty.
/// - The presence bit is cleared: the bit of the `mask` of the byte at `bit_offset`.
inline void clear_entry(std::vector<std::uint8_t>& bytes, std::size_t offset, std::size_t count,
                        std::size_t index, std::size_t bit_offset = 0, unsigned mask = 0) {
    static_cast<void>(splice_entry(bytes, offset, count, index, 0, [](std::uint8_t*) {
    }));
    set_bits(bytes, bit_offset, mask, false);
}

/// Visits the fields of a message after a change of the field with the `tag`, in order.
///
/// # Note
/// - The field with the `tag` is gone, or new if it `is_present`.
/// - `field(tag, old)` gets each field, with its old value if it isn't the changed one.
template <typename F>
void each_changed_field(MessageRef message, std::uint16_t tag, bool is_present, const F& field) {
    bool is_done = !is_present;
    for (const FieldRef old : message) {
        if (!is_done && old.tag > tag) {
            field(tag, std::optional<Bytes>());
            is_done = true;
        }
        if (old.tag != tag) {
            field(old.tag, std::optional<Bytes>(old.value));
        }
    }
    if (!is_done) {
        field(tag, std::optional<Bytes>());
    }
}

/// Writes the `bytes` of a message again, with the field with the `tag` changed.
///
/// # Note
/// - The field is gone, or is `len` bytes that `write(out)` writes if it `is_present`.
/// - A tag is never 0, and the shift of its bit is masked so the analyzer knows it.
template <typename W>
Error rewrite_message(std::vector<std::uint8_t>& bytes, std::uint16_t tag, bool is_present,
                      std::size_t len, const W& write) {
    const MessageRef message(detail::trusted, bytes);
    std::size_t count = 0;
    std::size_t high = 0;
    std::size_t values = 0;
    bool overflow = false;
    std::uint64_t bits = 0;
    each_changed_field(message, tag, is_present, [&](std::uint16_t t, std::optional<Bytes> old) {
        ++count;
        if (is_bit_tag(t)) {
            bits |= std::uint64_t{1} << ((t - 1) & 63);
        } else {
            ++high;
        }
        const std::size_t size = old ? old->size() : len;
        if (size > max_size - values) {
            overflow = true;
        } else {
            values += size;
        }
    });
    if (count == 0) {
        bytes.clear();
        return Error::None;
    }
    if (overflow || count > 0xFFFF) {
        return Error::TooLarge;
    }
    const std::size_t header = high_tags_offset + 2 * high + end_size * (count - 1);
    if (values > max_size - header) {
        return Error::TooLarge;
    }
    const std::size_t total = header + values;
    std::vector<std::uint8_t> out(total);
    detail::store_u16(out.data(), static_cast<std::uint16_t>(high));
    detail::store_u64(out.data() + 2, bits);
    std::uint8_t* high_tags = out.data() + high_tags_offset;
    EntryWriter entries(high_tags + 2 * high, count);
    each_changed_field(message, tag, is_present, [&](std::uint16_t t, std::optional<Bytes> old) {
        if (!is_bit_tag(t)) {
            high_tags = detail::store_u16(high_tags, t);
        }
        std::uint8_t* const at = entries.out();
        if (!old) {
            write(at);
            entries.end(at + len);
        } else {
            if (!old->empty()) {
                std::memcpy(at, old->data(), old->size());
            }
            entries.end(at + old->size());
        }
    });
    bytes = std::move(out);
    return Error::None;
}

/// Sets the field with the `tag` of the `bytes` of a message to the `source` of a value of `C`.
///
/// # Note
/// - A fixed-size field that is present is written in place.
/// - Else the bytes are written again, so the value can be from views of the old bytes.
/// - Nothing changes when it fails.
template <typename C, typename S>
Error set_field(std::vector<std::uint8_t>& bytes, std::uint16_t tag, const S& source) {
    std::size_t len = 0;
    if (const Error error = measure_source<C>(source, len, field_levels); error != Error::None) {
        return error;
    }
    const std::optional<Bytes> field = MessageRef(detail::trusted, bytes).find(tag);
    if (C::is_fixed && field) {
        write_source<C>(source, bytes.data() + (field->data() - bytes.data()));
        return Error::None;
    }
    return rewrite_message(bytes, tag, true, len, [&](std::uint8_t* out) {
        write_source<C>(source, out);
    });
}

/// Clears the field with the `tag` of the `bytes` of a message, so it is absent.
inline void clear_field(std::vector<std::uint8_t>& bytes, std::uint16_t tag) {
    if (MessageRef(detail::trusted, bytes).find(tag)) {
        static_cast<void>(rewrite_message(bytes, tag, false, 0, [](std::uint8_t*) {
        }));
    }
}

/// Sets the `bytes` of a variant to the case with the `tag` and the `source` of a value of `C`.
///
/// # Note
/// - Nothing changes when it fails.
/// - The bytes are written again, so the value can be from a view of the old bytes.
template <typename C, typename S>
Error set_case(std::vector<std::uint8_t>& bytes, std::uint16_t tag, const S& source) {
    std::size_t len = 2;
    if (const Error error = measure_source<C>(source, len, field_levels); error != Error::None) {
        return error;
    }
    if (const Error error = check_size(len); error != Error::None) {
        return error;
    }
    std::vector<std::uint8_t> out(len);
    write_source<C>(source, write_tag(out.data(), tag));
    bytes = std::move(out);
    return Error::None;
}

/// Sets the `bytes` of a variant to the case with the `tag`, which has no value.
inline void set_empty_case(std::vector<std::uint8_t>& bytes, std::uint16_t tag) {
    bytes.resize(2);
    write_tag(bytes.data(), tag);
}

} // namespace proto_packet::codec
