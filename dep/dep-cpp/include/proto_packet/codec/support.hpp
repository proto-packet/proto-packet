#pragma once

#include <algorithm>
#include <array>
#include <bit>
#include <compare>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <optional>
#include <span>
#include <string>
#include <string_view>
#include <vector>

#include <proto_packet/codec/collections.hpp>
#include <proto_packet/codec/scalars.hpp>
#include <proto_packet/codec/traits.hpp>
#include <proto_packet/types.hpp>

namespace proto_packet::codec {

/// The codec of a struct, a message or a variant `T`, which the generated code specializes.
template <typename T>
struct Type;

/// The size of the high count & the tag bits of a message, before its high tags.
inline constexpr std::size_t high_tags_offset = 10;

/// Checks if the `tag` of a field of a message is a bit of its tag bits, from 1 to 64.
constexpr bool is_bit_tag(std::uint16_t tag) noexcept {
    return tag <= 64;
}

/// Checks if the `tag` is one of the `tags`, which are from smallest to largest.
inline bool has_tag(std::span<const std::uint16_t> tags, std::uint16_t tag) noexcept {
    return std::ranges::binary_search(tags, tag);
}

/// The length of a message, as its fields are added.
class MessageSize {
public:
    /// Counts a field with the `tag`. Gets the length of the values, to add its value to.
    std::size_t& add(std::uint16_t tag) noexcept {
        ++count_;
        if (!is_bit_tag(tag)) {
            ++high_;
        }
        return values_;
    }

    /// Counts the `fields`. Fails if one has one of the known `tags`.
    Error add_unknown(const UnknownFields& fields, std::span<const std::uint16_t> tags) noexcept {
        for (const UnknownField& field : fields) {
            if (has_tag(tags, field.tag)) {
                return Error::InvalidMessage;
            }
            add(field.tag) += field.value.size();
        }
        return Error::None;
    }

    /// Adds the length of the message to `len`. Fails if it is past a limit.
    Error finish(std::size_t& len) const noexcept {
        if (count_ == 0) {
            return Error::None;
        }
        const std::size_t total = high_tags_offset + 2 * high_ + end_size * (count_ - 1) + values_;
        if (count_ > 0xFFFF || total > max_size) {
            return Error::TooLarge;
        }
        len += total;
        return Error::None;
    }

private:
    std::size_t count_ = 0;
    std::size_t high_ = 0;
    std::size_t values_ = 0;
};

/// A writer of a message, which writes the fields it doesn't know between the ones it does.
///
/// # Note
/// - Each field is counted with `add`, then `start` writes the header.
/// - Each present field is written in the order of the tags, from `begin(tag)` to `end`.
class MessageWriter {
public:
    /// Creates a writer of a message at `out`, with the `unknown` fields.
    MessageWriter(std::uint8_t* out, const UnknownFields& unknown) noexcept
        : start_(out), unknown_(unknown), next_(unknown.begin()), entries_(out, 0) {
        for (const UnknownField& field : unknown) {
            add(field.tag, true);
        }
    }

    /// Counts the field with the `tag` if it `is_present`.
    void add(std::uint16_t tag, bool is_present) noexcept {
        if (!is_present) {
            return;
        }
        ++count_;
        if (is_bit_tag(tag)) {
            bits_ |= std::uint64_t{1} << (tag - 1);
        } else {
            ++high_;
        }
    }

    /// Writes the header, after every field is counted.
    void start() noexcept {
        if (count_ == 0) {
            return;
        }
        detail::store_u16(start_, static_cast<std::uint16_t>(high_));
        detail::store_u64(start_ + 2, bits_);
        high_tags_ = start_ + high_tags_offset;
        entries_ = EntryWriter(high_tags_ + 2 * high_, count_);
    }

    /// Writes the unknown fields before the `tag`. Gets where the field with the `tag` goes.
    std::uint8_t* begin(std::uint16_t tag) noexcept {
        write_unknown(tag);
        if (!is_bit_tag(tag)) {
            high_tags_ = detail::store_u16(high_tags_, tag);
        }
        return entries_.out();
    }

    /// Ends the field that was written up to `end`.
    void end(std::uint8_t* end) noexcept {
        entries_.end(end);
    }

    /// Writes the rest of the unknown fields. Gets the end of the message.
    std::uint8_t* finish() noexcept {
        if (count_ == 0) {
            return start_;
        }
        write_unknown(0x10000);
        return entries_.out();
    }

private:
    /// Writes the unknown fields with a tag less than the `tag`.
    void write_unknown(std::uint32_t tag) noexcept {
        while (next_ != unknown_.end() && next_->tag < tag) {
            end(write_field(*next_++));
        }
    }

    /// Writes the unknown `field`. Gets its end.
    std::uint8_t* write_field(const UnknownField& field) noexcept {
        if (!is_bit_tag(field.tag)) {
            high_tags_ = detail::store_u16(high_tags_, field.tag);
        }
        std::uint8_t* out = entries_.out();
        if (!field.value.empty()) {
            std::memcpy(out, field.value.data(), field.value.size());
        }
        return out + field.value.size();
    }

    std::uint8_t* start_;
    const UnknownFields& unknown_;
    UnknownFields::const_iterator next_;
    EntryWriter entries_;
    std::uint8_t* high_tags_ = nullptr;
    std::size_t count_ = 0;
    std::size_t high_ = 0;
    std::uint64_t bits_ = 0;
};

/// Reads the fields of the `bytes` of a message with `field(tag, bytes)`, in the order of the tags.
template <typename F>
Error read_message(Bytes bytes, F&& field) {
    if (bytes.empty()) {
        return Error::None;
    }
    if (bytes.size() < high_tags_offset) {
        return Error::TooShort;
    }
    const std::size_t high = detail::load_u16(bytes.data());
    std::uint64_t bits = detail::load_u64(bytes.data() + 2);
    const std::size_t count = static_cast<std::size_t>(std::popcount(bits)) + high;
    if (count == 0) {
        return Error::InvalidMessage;
    }
    if (bytes.size() < high_tags_offset + 2 * high + end_size * (count - 1)) {
        return Error::TooShort;
    }
    const std::uint8_t* high_tags = bytes.data() + high_tags_offset;
    for (std::size_t i = 0; i < high; ++i) {
        const std::uint16_t tag = detail::load_u16(high_tags + 2 * i);
        if (is_bit_tag(tag) || (i > 0 && tag <= detail::load_u16(high_tags + 2 * i - 2))) {
            return Error::InvalidMessage;
        }
    }
    const Bytes entries = bytes.subspan(high_tags_offset + 2 * high);
    return read_entries(entries, count, [&](std::size_t i, Bytes value) {
        std::uint16_t tag = 0;
        if (bits != 0) {
            tag = static_cast<std::uint16_t>(std::countr_zero(bits) + 1);
            bits &= bits - 1;
        } else {
            tag = detail::load_u16(high_tags + 2 * (i - (count - high)));
        }
        return field(tag, value);
    });
}

/// Checks that the `bytes` of a struct have its header of `size` bytes.
inline Error check_header(Bytes bytes, std::size_t size) noexcept {
    return bytes.size() < size ? Error::TooShort : Error::None;
}

/// Checks that the bits of a `byte` past the `used` ones are zeros.
inline Error check_padding(std::uint8_t byte, int used) noexcept {
    return (byte >> used) == 0 ? Error::None : Error::InvalidBitPadding;
}

/// Adds the length of an optional field of a struct to `len`, which has a presence bit.
///
/// # Note
/// - An absent fixed-size value is zeros, & an absent variable-size value is no bytes.
template <typename C>
Error measure_slot(const std::optional<typename C::Value>& value, std::size_t& len,
                   int levels = max_levels) {
    if (value) {
        return measure_value<C>(*value, len, levels);
    }
    len += C::is_fixed ? C::size : 0;
    return Error::None;
}

/// Writes an optional field of a struct, which has a presence bit. Gets the end of it.
template <typename C>
std::uint8_t* write_slot(const std::optional<typename C::Value>& value, std::uint8_t* out) {
    if (value) {
        return C::write(*value, out);
    }
    if constexpr (C::is_fixed && C::size > 0) {
        std::memset(out, 0, C::size);
    }
    return out + (C::is_fixed ? C::size : 0);
}

/// Reads an optional fixed-size field of a struct at `p`, which `is_present` if its bit is set.
template <typename C>
Error read_fixed_slot(const std::uint8_t* p, std::optional<typename C::Value>& value,
                      bool is_present, int levels = max_levels) {
    if (is_present) {
        return read_fixed_value<C>(p, value.emplace(), levels);
    }
    value.reset();
    return detail::is_zeros(p, C::size) ? Error::None : Error::InvalidOptional;
}

/// Reads an optional `bool` field of a struct, which `is_present` if its bit is set.
inline Error read_bit_slot(std::optional<bool>& value, bool is_present, bool bit) noexcept {
    if (is_present) {
        value = bit;
        return Error::None;
    }
    value.reset();
    return bit ? Error::InvalidOptional : Error::None;
}

/// A reader of the entries of an end list, one after another.
class EntryReader {
public:
    /// Creates a reader of the `count` entries of the `bytes`, which start with their end list.
    ///
    /// # Note
    /// - The `bytes` have at least the end list.
    EntryReader(Bytes bytes, std::size_t count) noexcept
        : bytes_(bytes), count_(count), start_(end_size * (count - 1)) {}

    /// Reads the next entry into the `entry`.
    Error next(Bytes& entry) noexcept {
        const std::size_t end = index_ + 1 < count_
                                    ? detail::load_u32(bytes_.data() + end_size * index_)
                                    : bytes_.size();
        if (end < start_ || end > bytes_.size()) {
            return Error::InvalidEnd;
        }
        entry = bytes_.subspan(start_, end - start_);
        start_ = end;
        ++index_;
        return Error::None;
    }

    /// Reads the next entry into the `value` of the codec `C`.
    template <typename C>
    Error read(C::Value& value, int levels = max_levels) {
        Bytes entry;
        if (const Error error = next(entry); error != Error::None) {
            return error;
        }
        return read_value<C>(entry, value, levels);
    }

    /// Reads the next entry into an optional field, which `is_present` if its bit is set.
    template <typename C>
    Error read_slot(std::optional<typename C::Value>& value, bool is_present,
                    int levels = max_levels) {
        Bytes entry;
        if (const Error error = next(entry); error != Error::None) {
            return error;
        }
        if (is_present) {
            return read_value<C>(entry, value.emplace(), levels);
        }
        value.reset();
        return entry.empty() ? Error::None : Error::InvalidOptional;
    }

private:
    Bytes bytes_;
    std::size_t count_;
    std::size_t start_;
    std::size_t index_ = 0;
};

/// Adds the field with the `tag` & the encoded `value` to the unknown `fields` of a message.
inline Error add_unknown_field(std::uint16_t tag, Bytes value, UnknownFields& fields) {
    fields.insert(tag, std::vector<std::uint8_t>(value.begin(), value.end()));
    return Error::None;
}

/// Writes the tag number of a case of a variant. Gets the end of it.
inline std::uint8_t* write_tag(std::uint8_t* out, std::uint16_t tag) noexcept {
    return detail::store_u16(out, tag);
}

/// Reads the tag number of a case of a variant, at the start of its `bytes`.
inline Error read_tag(Bytes bytes, std::uint16_t& tag) noexcept {
    if (bytes.size() < 2) {
        return Error::TooShort;
    }
    tag = detail::load_u16(bytes.data());
    return Error::None;
}

/// Adds the length of the unknown `value` of a variant to `len`, without its tag.
///
/// Fails if its tag is 0 or one of the known `tags`.
inline Error measure_unknown_case(const UnknownCase& value, std::span<const std::uint16_t> tags,
                                  std::size_t& len) noexcept {
    if (value.tag == 0 || has_tag(tags, value.tag)) {
        return Error::InvalidVariant;
    }
    len += value.value.size();
    return Error::None;
}

/// Writes the unknown `value` of a variant, with its tag. Gets the end of it.
inline std::uint8_t* write_unknown_case(const UnknownCase& value, std::uint8_t* out) noexcept {
    out = write_tag(out, value.tag);
    if (!value.value.empty()) {
        std::memcpy(out, value.value.data(), value.value.size());
    }
    return out + value.value.size();
}

/// Sets the unknown `value` of a variant to the `tag` & the `bytes` of its value.
inline Error read_unknown_case(std::uint16_t tag, Bytes bytes, UnknownCase& value) {
    if (tag == 0) {
        return Error::InvalidVariant;
    }
    value.tag = tag;
    value.value.assign(bytes.begin(), bytes.end());
    return Error::None;
}

/// Reads the bytes of the value of a case without a value, which has none.
inline Error read_empty_case(Bytes bytes) noexcept {
    return bytes.empty() ? Error::None : Error::TooLong;
}

/// Encodes the `value` of the codec `C` to the `bytes`. Fails if it can't be encoded.
template <typename C>
Error encode_to(const typename C::Value& value, std::vector<std::uint8_t>& bytes) {
    std::size_t len = 0;
    if (const Error error = measure_value<C>(value, len); error != Error::None) {
        return error;
    }
    bytes.resize(len);
    C::write(value, bytes.data());
    return Error::None;
}

/// Writes the compact JSON of the `value` of the codec `C` to the `text`, which it replaces.
template <typename C>
Error write_json_to(const typename C::Value& value, std::string& text) {
    text.clear();
    JsonWriter writer(text);
    return C::write_json(writer, value);
}

/// Reads the JSON `text` of a value of the codec `C` into the `value`.
template <typename C>
Error read_json_from(std::string_view text, typename C::Value& value) {
    if (!detail::is_utf8(text)) {
        return Error::InvalidUtf8;
    }
    JsonReader reader(text);
    if (const Error error = read_json_value<C>(reader, value); error != Error::None) {
        return error;
    }
    return reader.finish();
}

/// Compares the values `a` & `b` of the codec `C`, by their encoded bytes.
///
/// # Note
/// - A value that can't be encoded comes after one that can.
template <typename C>
std::strong_ordering compare_encoded(const typename C::Value& a, const typename C::Value& b) {
    std::vector<std::uint8_t> x;
    std::vector<std::uint8_t> y;
    const bool has_x = encode_to<C>(a, x) == Error::None;
    const bool has_y = encode_to<C>(b, y) == Error::None;
    if (has_x != has_y) {
        return has_x ? std::strong_ordering::less : std::strong_ordering::greater;
    }
    return std::lexicographical_compare_three_way(x.begin(), x.end(), y.begin(), y.end());
}

/// Reads the members of a JSON object, with `member(key)` for each.
template <typename F>
Error read_object(JsonReader& in, F&& member) {
    if (const Error error = in.begin_object(); error != Error::None) {
        return error;
    }
    std::string scratch;
    std::string_view key;
    bool more = true;
    while (true) {
        if (const Error error = in.next_key(more, key, scratch); error != Error::None || !more) {
            return error;
        }
        if (const Error error = member(key); error != Error::None) {
            return error;
        }
    }
}

/// Reads the JSON value of a field that isn't optional, which was `seen` if it was read before.
template <typename C>
Error read_json_field(JsonReader& in, typename C::Value& value, bool& seen,
                      int levels = max_levels) {
    if (seen) {
        return Error::RepeatedField;
    }
    seen = true;
    return read_json_value<C>(in, value, levels);
}

/// Reads the JSON value of an optional field of a struct or a message into its `slot`.
///
/// # Note
/// - A `null` leaves the slot absent, unless the type of the value is optional.
template <typename C>
Error read_json_slot(JsonReader& in, std::optional<typename C::Value>& slot,
                     int levels = max_levels) {
    if constexpr (!C::is_optional) {
        if (in.null()) {
            return Error::None;
        }
    }
    if (slot) {
        return Error::RepeatedField;
    }
    return read_json_value<C>(in, slot.emplace(), levels);
}

/// Reads JSON base-64 text into the `bytes`.
inline Error read_base64(JsonReader& in, std::vector<std::uint8_t>& bytes) {
    std::string text;
    if (const Error error = in.string(text); error != Error::None) {
        return error;
    }
    return detail::read_base64(text, bytes) ? Error::None : Error::InvalidText;
}

/// Reads the JSON base-64 text of the encoded value of a field of a message into its `slot`.
template <typename C>
Error read_json_encoded_slot(JsonReader& in, std::optional<typename C::Value>& slot,
                             int levels = max_levels) {
    std::vector<std::uint8_t> bytes;
    if (const Error error = read_base64(in, bytes); error != Error::None) {
        return error;
    }
    if (slot) {
        return Error::RepeatedField;
    }
    return read_value<C>(bytes, slot.emplace(), levels);
}

/// Reads the JSON value of the `key` that a message doesn't know into its unknown `fields`.
///
/// # Note
/// - A key that isn't a tag number is a name the reader doesn't know, so its value is skipped.
inline Error read_json_unknown_field(JsonReader& in, std::string_view key, UnknownFields& fields) {
    const std::uint16_t tag = parse_tag(key);
    if (tag == 0) {
        return in.skip();
    }
    std::vector<std::uint8_t> bytes;
    if (const Error error = read_base64(in, bytes); error != Error::None) {
        return error;
    }
    return fields.insert(tag, std::move(bytes)) ? Error::None : Error::RepeatedField;
}

/// Writes the JSON entries of the unknown `fields` of a message: the tags & the base-64 bytes.
inline void write_unknown_fields(JsonWriter& out, const UnknownFields& fields, bool& first) {
    for (const UnknownField& field : fields) {
        out.comma(first);
        out.put('"');
        out.number(field.tag);
        out.raw("\":");
        out.base64(field.value.data(), field.value.size());
    }
}

/// Checks that each field that isn't optional was `seen`.
template <std::size_t N>
Error check_seen(const std::array<bool, N>& seen) noexcept {
    for (const bool is_seen : seen) {
        if (!is_seen) {
            return Error::MissingField;
        }
    }
    return Error::None;
}

/// Writes the JSON of the case with the `name`, before its value. (ex: `{"Circle":`)
inline void begin_case(JsonWriter& out, std::string_view name) {
    out.put('{');
    out.key(name);
}

/// Writes the end of the JSON of a case, after its value.
inline void end_case(JsonWriter& out) {
    out.put('}');
}

/// Writes the JSON of the unknown `value` of a variant. (ex: `{"7":"AQID"}`)
inline void write_unknown_case_json(JsonWriter& out, const UnknownCase& value) {
    out.raw("{\"");
    out.number(value.tag);
    out.raw("\":");
    out.base64(value.value.data(), value.value.size());
    out.put('}');
}

/// A reader of the JSON of a case of a variant: its name, or an object of its one key.
class CaseReader {
public:
    /// Creates a reader of a case with the `in` reader.
    explicit CaseReader(JsonReader& in) noexcept
        : in_(in) {}

    /// Reads the name of a case without a value, or the key of the object of a case.
    Error open() {
        if (in_.peek() == '"') {
            is_name_ = true;
            return in_.string(key_, scratch_);
        }
        if (const Error error = in_.begin_object(); error != Error::None) {
            return error;
        }
        bool more = true;
        if (const Error error = in_.next_key(more, key_, scratch_); error != Error::None) {
            return error;
        }
        return more ? Error::None : Error::UnknownCase;
    }

    /// Checks if the case is a name, with no value.
    bool is_name() const noexcept {
        return is_name_;
    }

    /// Gets the name of the case, or the text of its tag number.
    std::string_view key() const noexcept {
        return key_;
    }

    /// Reads the `null` value of a case without a value.
    Error read_empty() noexcept {
        return in_.null() ? Error::None : Error::InvalidJson;
    }

    /// Reads the base-64 bytes of a case without a value, which has none.
    Error read_encoded_empty() {
        std::vector<std::uint8_t> bytes;
        if (const Error error = read_base64(in_, bytes); error != Error::None) {
            return error;
        }
        return read_empty_case(bytes);
    }

    /// Reads the base-64 bytes of the encoded `value` of a case of the codec `C`.
    template <typename C>
    Error read_encoded(C::Value& value, int levels = max_levels) {
        std::vector<std::uint8_t> bytes;
        if (const Error error = read_base64(in_, bytes); error != Error::None) {
            return error;
        }
        return read_value<C>(bytes, value, levels);
    }

    /// Reads the case the variant doesn't know into the `value`.
    Error read_unknown(UnknownCase& value) {
        value.tag = parse_tag(key_);
        if (value.tag == 0) {
            return Error::UnknownCase;
        }
        return read_base64(in_, value.value);
    }

    /// Checks that the object of the case has no other key.
    Error close() {
        bool more = true;
        std::string_view key;
        if (const Error error = in_.next_key(more, key, scratch_); error != Error::None) {
            return error;
        }
        return more ? Error::UnknownCase : Error::None;
    }

private:
    JsonReader& in_;
    std::string scratch_;
    std::string_view key_;
    bool is_name_ = false;
};

} // namespace proto_packet::codec
