#pragma once

#include <array>
#include <bit>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <limits>
#include <optional>
#include <ranges>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include <proto_packet/codec/scalars.hpp>
#include <proto_packet/codec/traits.hpp>
#include <proto_packet/detail/deprecated.hpp>
#include <proto_packet/order.hpp>

PROTO_PACKET_ALLOW_DEPRECATED_BEGIN

namespace proto_packet::codec {

/// The encoding of a sequence of the elements of the codec `E`: a list or an array.
template <typename E>
struct Elements {
    using Value = E::Value;

    /// Gets the size of the bits of `count` `bool` elements of an array.
    static constexpr std::size_t bits_size(std::size_t count) noexcept {
        return count / 8 + (count % 8 != 0 ? 1 : 0);
    }

    /// Gets the size of a bitset of `count` bits, with its end bit.
    static constexpr std::size_t bitset_size(std::size_t count) noexcept {
        return count == 0 ? 0 : count / 8 + 1;
    }

    /// Adds the length of the `count` `values` to `len`, as a list if it `is_list`.
    ///
    /// # Note
    /// - A list has a count and ends when its elements aren't fixed-size or have no size.
    template <typename R>
    static Error measure(const R& values, std::size_t count, bool is_list, std::size_t& len,
                         int levels) {
        if (count == 0) {
            return Error::None;
        }
        if constexpr (E::is_bool) {
            const std::size_t size = is_list ? bitset_size(count) : bits_size(count);
            if (size > (std::numeric_limits<std::size_t>::max)() - len) {
                return Error::TooLarge;
            }
            len += size;
            return Error::None;
        } else {
            const bool has_ends = !E::is_fixed || (is_list && E::size == 0);
            std::size_t total = 0;
            if (has_ends) {
                const std::size_t prefix = is_list ? 4 : 0;
                if (count > max_size || count - 1 > (max_size - prefix) / end_size) {
                    return Error::TooLarge;
                }
                total = end_size * (count - 1) + prefix;
            }
            const std::size_t limit =
                has_ends ? max_size : (std::numeric_limits<std::size_t>::max)();
            for (const Value& value : values) {
                std::size_t item = 0;
                if (const Error error = measure_value<E>(value, item, levels);
                    error != Error::None) {
                    return error;
                }
                if (item > limit - total) {
                    return Error::TooLarge;
                }
                total += item;
            }
            if (total > (std::numeric_limits<std::size_t>::max)() - len) {
                return Error::TooLarge;
            }
            len += total;
            return Error::None;
        }
    }

    /// Writes the `count` `values`, as a list if it `is_list`. Returns the end.
    template <typename R>
    static std::uint8_t* write(const R& values, std::size_t count, bool is_list,
                               std::uint8_t* out) {
        if (count == 0) {
            return out;
        }
        if constexpr (E::is_bool) {
            const std::size_t size = is_list ? bitset_size(count) : bits_size(count);
            std::memset(out, 0, size);
            std::size_t i = 0;
            for (const bool value : values) {
                out[i / 8] = static_cast<std::uint8_t>(out[i / 8] | (value ? 1U : 0U) << (i % 8));
                ++i;
            }
            if (is_list) {
                out[count / 8] = static_cast<std::uint8_t>(out[count / 8] | 1U << (count % 8));
            }
            return out + size;
        } else if (E::is_fixed && (E::size > 0 || !is_list)) {
            for (const Value& value : values) {
                out = E::write(value, out);
            }
            return out;
        } else {
            if (is_list) {
                out = detail::store_size(out, count);
            }
            EntryWriter entries(out, count);
            for (const Value& value : values) {
                entries.end(E::write(value, entries.out()));
            }
            return entries.out();
        }
    }

    /// Reads the bits of the `bytes` of a list, which are a bitset. Gets each bit with `add`.
    template <typename F>
    static Error read_bitset(Bytes bytes, F&& add) {
        if (bytes.empty()) {
            return Error::None;
        }
        if (bytes.size() > (std::numeric_limits<std::size_t>::max)() / 8) {
            return Error::TooLarge;
        }
        const std::uint8_t last = bytes.back();
        if (last == 0 || (bytes.size() == 1 && last == 1)) {
            return Error::InvalidBitPadding;
        }
        const auto top = static_cast<std::size_t>(7 - std::countl_zero(last));
        const std::size_t count = 8 * (bytes.size() - 1) + top;
        for (std::size_t i = 0; i < count; ++i) {
            add((bytes[i / 8] >> (i % 8) & 1) != 0);
        }
        return Error::None;
    }

    /// Reads the `count` bits of the `bytes` of an array. Gets each bit with `add`.
    template <typename F>
    static Error read_bits(Bytes bytes, std::size_t count, F&& add) {
        if (bytes.size() != bits_size(count)) {
            return bytes.size() < bits_size(count) ? Error::TooShort : Error::TooLong;
        }
        if (count % 8 != 0 && bytes.back() >> (count % 8) != 0) {
            return Error::InvalidBitPadding;
        }
        for (std::size_t i = 0; i < count; ++i) {
            add((bytes[i / 8] >> (i % 8) & 1) != 0);
        }
        return Error::None;
    }

    /// Reads the `count` elements of the `bytes` of an array, into `slot(i)`.
    template <typename F>
    static Error read_array(Bytes bytes, std::size_t count, int levels, F&& slot) {
        if constexpr (E::is_fixed) {
            if constexpr (E::size == 0) {
                if (!bytes.empty()) {
                    return Error::TooLong;
                }
            } else {
                if (count > bytes.size() / E::size) {
                    return Error::TooShort;
                }
                const std::size_t expected = count * E::size;
                if (bytes.size() != expected) {
                    return bytes.size() < expected ? Error::TooShort : Error::TooLong;
                }
            }
            for (std::size_t i = 0; i < count; ++i) {
                const std::uint8_t* p = bytes.data() + i * E::size;
                if (const Error error = read_fixed_value<E>(p, slot(i), levels);
                    error != Error::None) {
                    return error;
                }
            }
            return Error::None;
        } else {
            return read_entries(bytes, count, [&](std::size_t i, Bytes entry) {
                return read_value<E>(entry, slot(i), levels);
            });
        }
    }

    /// Reads the `bytes` of a list into the `values`, which it clears first.
    static Error read_list(Bytes bytes, std::vector<Value>& values, int levels) {
        values.clear();
        if (bytes.empty()) {
            return Error::None;
        }
        if constexpr (E::is_bool) {
            return read_bitset(bytes, [&](bool bit) {
                values.push_back(bit);
            });
        } else if constexpr (E::is_fixed && E::size > 0) {
            if (bytes.size() % E::size != 0) {
                return Error::InvalidList;
            }
            values.resize(bytes.size() / E::size);
            return read_array(bytes, values.size(), levels, [&](std::size_t i) -> Value& {
                return values[i];
            });
        } else {
            if (bytes.size() < 4) {
                return Error::TooShort;
            }
            const std::size_t count = detail::load_u32(bytes.data());
            if (count == 0) {
                return Error::InvalidList;
            }
            const Bytes rest = bytes.subspan(4);
            if (count - 1 > rest.size() / end_size) {
                return Error::TooShort;
            }
            values.resize(count);
            return read_entries(rest, count, [&](std::size_t i, Bytes entry) {
                return read_value<E>(entry, values[i], levels);
            });
        }
    }

    /// Writes the JSON array of the `values`.
    template <typename R>
    static Error write_json(JsonWriter& out, const R& values) {
        out.put('[');
        bool first = true;
        for (const auto& value : values) {
            out.comma(first);
            if (const Error error = E::write_json(out, value); error != Error::None) {
                return error;
            }
        }
        out.put(']');
        return Error::None;
    }

    /// Reads a JSON array, and each of its elements with `add(in)`.
    template <typename F>
    static Error read_json(JsonReader& in, F&& add) {
        if (const Error error = in.begin_array(); error != Error::None) {
            return error;
        }
        bool more = true;
        while (true) {
            if (const Error error = in.next_element(more); error != Error::None || !more) {
                return error;
            }
            if (const Error error = add(in); error != Error::None) {
                return error;
            }
        }
    }
};

/// A list `[]E`, as a `std::vector`.
template <typename E>
struct List : Traits {
    using Value = std::vector<typename E::Value>;
    using Seq = Elements<E>;

    static Error measure(const Value& value, std::size_t& len, int levels) {
        return Seq::measure(value, value.size(), true, len, levels);
    }

    static std::uint8_t* write(const Value& value, std::uint8_t* out) {
        return Seq::write(value, value.size(), true, out);
    }

    static Error read(Bytes bytes, Value& value, int levels) {
        return Seq::read_list(bytes, value, levels);
    }

    static Error write_json(JsonWriter& out, const Value& value) {
        if constexpr (E::is_byte) {
            out.base64(value.data(), value.size());
            return Error::None;
        } else {
            return Seq::write_json(out, value);
        }
    }

    static Error read_json(JsonReader& in, Value& value, int levels) {
        value.clear();
        if constexpr (E::is_byte) {
            std::string text;
            if (const Error error = in.string(text); error != Error::None) {
                return error;
            }
            return detail::read_base64(text, value) ? Error::None : Error::InvalidText;
        } else {
            return Seq::read_json(in, [&](JsonReader& reader) {
                typename E::Value element{};
                if (const Error error = read_json_value<E>(reader, element, levels);
                    error != Error::None) {
                    return error;
                }
                value.push_back(std::move(element));
                return Error::None;
            });
        }
    }
};

/// A `bitset`, which is encoded like a list of `bool`.
using BitsetCodec = List<Bool>;

/// A set `set<E>`, in the order of the format.
template <typename E>
struct SetCodec : Traits {
    using Value = Set<typename E::Value>;
    using Seq = Elements<E>;

    static Error measure(const Value& value, std::size_t& len, int levels) {
        return Seq::measure(value, value.size(), true, len, levels);
    }

    static std::uint8_t* write(const Value& value, std::uint8_t* out) {
        return Seq::write(value, value.size(), true, out);
    }

    static Error read(Bytes bytes, Value& value, int levels) {
        std::vector<typename E::Value> elements;
        if (const Error error = Seq::read_list(bytes, elements, levels); error != Error::None) {
            return error;
        }
        value.clear();
        for (std::size_t i = 0; i < elements.size(); ++i) {
            const typename E::Value& element = elements[i];
            if (!value.empty() && !Less()(*value.rbegin(), element)) {
                return Error::InvalidSet;
            }
            value.emplace_hint(value.end(), std::move(elements[i]));
        }
        return Error::None;
    }

    static Error write_json(JsonWriter& out, const Value& value) {
        return Seq::write_json(out, value);
    }

    static Error read_json(JsonReader& in, Value& value, int levels) {
        value.clear();
        return Seq::read_json(in, [&](JsonReader& reader) {
            typename E::Value element{};
            if (const Error error = read_json_value<E>(reader, element, levels);
                error != Error::None) {
                return error;
            }
            return value.insert(std::move(element)).second ? Error::None : Error::RepeatedKey;
        });
    }
};

/// A map `map<K, V>`, in the order of the format.
///
/// # Note
/// - The encoding is where the keys end, the list of the keys and the array of the values.
/// - A JSON map is an object when its keys are text, and a list of `[key, value]` pairs if not.
template <typename K, typename V>
struct MapCodec : Traits {
    using Value = Map<typename K::Value, typename V::Value>;

    static Error measure(const Value& value, std::size_t& len, int levels) {
        if (value.empty()) {
            return Error::None;
        }
        std::size_t keys = 0;
        const auto key_view = std::views::keys(value);
        if (const Error error = Elements<K>::measure(key_view, value.size(), true, keys, levels);
            error != Error::None) {
            return error;
        }
        if (keys > max_size - 4) {
            return Error::TooLarge;
        }
        len += 4 + keys;
        const auto value_view = std::views::values(value);
        return Elements<V>::measure(value_view, value.size(), false, len, levels);
    }

    static std::uint8_t* write(const Value& value, std::uint8_t* out) {
        if (value.empty()) {
            return out;
        }
        std::uint8_t* const start = out;
        out = Elements<K>::write(std::views::keys(value), value.size(), true, out + 4);
        detail::store_size(start, static_cast<std::size_t>(out - start));
        return Elements<V>::write(std::views::values(value), value.size(), false, out);
    }

    static Error read(Bytes bytes, Value& value, int levels) {
        value.clear();
        if (bytes.empty()) {
            return Error::None;
        }
        if (bytes.size() < 4) {
            return Error::TooShort;
        }
        const std::size_t keys_end = detail::load_u32(bytes.data());
        if (keys_end <= 4 || keys_end > bytes.size()) {
            return Error::InvalidMap;
        }
        std::vector<typename K::Value> keys;
        const Bytes key_bytes = bytes.subspan(4, keys_end - 4);
        if (const Error error = Elements<K>::read_list(key_bytes, keys, levels);
            error != Error::None) {
            return error;
        }
        for (std::size_t i = 1; i < keys.size(); ++i) {
            const typename K::Value& previous = keys[i - 1];
            const typename K::Value& next = keys[i];
            if (!Less()(previous, next)) {
                return Error::InvalidMap;
            }
        }
        return read_values(bytes.subspan(keys_end), keys, value, levels);
    }

    /// Reads the array of the values of the `keys` from the `bytes`, into the map `value`.
    static Error read_values(Bytes bytes, std::vector<typename K::Value>& keys, Value& value,
                             int levels) {
        if constexpr (V::is_bool) {
            std::size_t i = 0;
            return Elements<V>::read_bits(bytes, keys.size(), [&](bool bit) {
                value.emplace_hint(value.end(), std::move(keys[i++]), bit);
            });
        } else {
            std::vector<typename V::Value> values(keys.size());
            const Error error = Elements<V>::read_array(bytes, keys.size(), levels,
                                                        [&](std::size_t i) -> V::Value& {
                                                            return values[i];
                                                        });
            if (error != Error::None) {
                return error;
            }
            for (std::size_t i = 0; i < keys.size(); ++i) {
                value.emplace_hint(value.end(), std::move(keys[i]), std::move(values[i]));
            }
            return Error::None;
        }
    }

    static Error write_json(JsonWriter& out, const Value& value) {
        out.put(K::is_text_key ? '{' : '[');
        bool first = true;
        for (const auto& [key, element] : value) {
            out.comma(first);
            if (const Error error = write_entry(out, key, element); error != Error::None) {
                return error;
            }
        }
        out.put(K::is_text_key ? '}' : ']');
        return Error::None;
    }

    /// Writes the JSON of the entry of the `key` and the `element`.
    static Error write_entry(JsonWriter& out, const K::Value& key, const V::Value& element) {
        if constexpr (K::is_text_key) {
            if (const Error error = K::write_key(out, key); error != Error::None) {
                return error;
            }
            out.put(':');
        } else {
            out.put('[');
            if (const Error error = K::write_json(out, key); error != Error::None) {
                return error;
            }
            out.put(',');
        }
        if (const Error error = V::write_json(out, element); error != Error::None) {
            return error;
        }
        if constexpr (!K::is_text_key) {
            out.put(']');
        }
        return Error::None;
    }

    static Error read_json(JsonReader& in, Value& value, int levels) {
        value.clear();
        if constexpr (K::is_text_key) {
            return read_json_object(in, value, levels);
        } else {
            return Elements<K>::read_json(in, [&](JsonReader& reader) {
                return read_json_pair(reader, value, levels);
            });
        }
    }

    /// Reads a JSON object of the entries into the `value`.
    static Error read_json_object(JsonReader& in, Value& value, int levels) {
        if (const Error error = in.begin_object(); error != Error::None) {
            return error;
        }
        std::string scratch;
        while (true) {
            bool more = true;
            std::string_view text;
            if (const Error error = in.next_key(more, text, scratch);
                error != Error::None || !more) {
                return error;
            }
            typename K::Value key{};
            if (const Error error = K::read_key(text, key); error != Error::None) {
                return error;
            }
            if (const Error error = add(in, std::move(key), value, levels); error != Error::None) {
                return error;
            }
        }
    }

    /// Reads a JSON pair of a key and a value into the `value`.
    static Error read_json_pair(JsonReader& in, Value& value, int levels) {
        if (const Error error = in.begin_array(); error != Error::None) {
            return error;
        }
        bool more = true;
        if (const Error error = in.next_element(more); error != Error::None || !more) {
            return error == Error::None ? Error::InvalidJson : error;
        }
        typename K::Value key{};
        if (const Error error = read_json_value<K>(in, key, levels); error != Error::None) {
            return error;
        }
        if (const Error error = in.next_element(more); error != Error::None || !more) {
            return error == Error::None ? Error::InvalidJson : error;
        }
        if (const Error error = add(in, std::move(key), value, levels); error != Error::None) {
            return error;
        }
        if (const Error error = in.next_element(more); error != Error::None || more) {
            return error == Error::None ? Error::InvalidJson : error;
        }
        return Error::None;
    }

    /// Reads the JSON value of the `key` and adds the entry. Fails if the `key` is there.
    static Error add(JsonReader& in, K::Value&& key, Value& value, int levels) {
        typename V::Value element{};
        if (const Error error = read_json_value<V>(in, element, levels); error != Error::None) {
            return error;
        }
        if (!value.emplace(std::move(key), std::move(element)).second) {
            return Error::RepeatedKey;
        }
        return Error::None;
    }
};

/// An array `[N]E`, as a `std::array`.
///
/// # Note
/// - The elements are back to back if fixed-size, bits if `bool`, and after ends if not.
template <typename E, std::size_t N>
struct Array : Traits {
    using Value = std::array<typename E::Value, N>;
    using Seq = Elements<E>;

    static constexpr bool is_fixed = E::is_fixed;
    static constexpr std::size_t size = E::is_bool ? (N + 7) / 8 : E::size * N;

    static Error measure(const Value& value, std::size_t& len, int levels) {
        return Seq::measure(value, N, false, len, levels);
    }

    static std::uint8_t* write(const Value& value, std::uint8_t* out) {
        return Seq::write(value, N, false, out);
    }

    static Error read_fixed(const std::uint8_t* p, Value& value, int levels) {
        return read(Bytes(p, size), value, levels);
    }

    static Error read(Bytes bytes, Value& value, int levels) {
        if constexpr (E::is_bool) {
            std::size_t i = 0;
            return Seq::read_bits(bytes, N, [&](bool bit) {
                value[i++] = bit;
            });
        } else {
            return Seq::read_array(bytes, N, levels, [&](std::size_t i) -> E::Value& {
                return value[i];
            });
        }
    }

    static Error write_json(JsonWriter& out, const Value& value) {
        if constexpr (E::is_byte) {
            out.base64(value.data(), N);
            return Error::None;
        } else {
            return Seq::write_json(out, value);
        }
    }

    static Error read_json(JsonReader& in, Value& value, int levels) {
        if constexpr (E::is_byte) {
            std::string text;
            if (const Error error = in.string(text); error != Error::None) {
                return error;
            }
            if (text.size() % 4 != 0) {
                return Error::InvalidText;
            }
            constexpr std::size_t expected_text = (N / 3 + (N % 3 != 0 ? 1 : 0)) * 4;
            if (text.size() != expected_text) {
                return Error::InvalidJson;
            }
            std::vector<std::uint8_t> bytes;
            if (!detail::read_base64(text, bytes)) {
                return Error::InvalidText;
            }
            if (bytes.size() != N) {
                return Error::InvalidJson;
            }
            if constexpr (N > 0) {
                std::memcpy(value.data(), bytes.data(), N);
            }
            return Error::None;
        } else {
            std::size_t i = 0;
            const Error error = Seq::read_json(in, [&](JsonReader& reader) {
                if (i == N) {
                    return Error::InvalidJson;
                }
                return read_json_value<E>(reader, value[i++], levels);
            });
            if (error != Error::None) {
                return error;
            }
            return i == N ? Error::None : Error::InvalidJson;
        }
    }
};

/// An option `option<E>`, as a `std::optional`.
///
/// # Note
/// - A present value is `0x01` and the value, and an absent one is `0x00` and zeros in its place.
/// - An enum or a variant has no presence byte: an absent one is `0x0000` or no bytes.
/// - In JSON, an absent value is `null`, or `[]` if the `E` is optional too, as `[value]` is.
template <typename E>
struct Option : Traits {
    using Value = std::optional<typename E::Value>;

    /// Checks if the value is after a presence byte.
    static constexpr bool has_presence = !E::is_never_zero;

    static constexpr bool is_fixed = E::is_fixed;
    static constexpr std::size_t size = E::size + (has_presence ? 1 : 0);
    static constexpr bool is_optional = true;

    static Error measure(const Value& value, std::size_t& len, int levels) {
        len += has_presence ? 1 : 0;
        if (!value) {
            len += E::is_fixed ? E::size : 0;
            return Error::None;
        }
        return measure_value<E>(*value, len, levels);
    }

    static std::uint8_t* write(const Value& value, std::uint8_t* out) {
        if constexpr (has_presence) {
            *out++ = value ? 1 : 0;
        }
        if (value) {
            return E::write(*value, out);
        }
        if constexpr (E::is_fixed) {
            std::memset(out, 0, E::size);
        }
        return out + E::size;
    }

    static Error read_fixed(const std::uint8_t* p, Value& value, int levels) {
        return read(Bytes(p, size), value, levels);
    }

    static Error read(Bytes bytes, Value& value, int levels) {
        if constexpr (has_presence) {
            if (bytes.empty()) {
                return Error::TooShort;
            }
            const std::uint8_t presence = bytes[0];
            const Bytes rest = bytes.subspan(1);
            if (presence == 1) {
                return read_value<E>(rest, value.emplace(), levels);
            }
            if (presence != 0) {
                return Error::InvalidOptional;
            }
            value.reset();
            if (rest.size() != (E::is_fixed ? E::size : 0)) {
                return rest.size() < E::size ? Error::TooShort : Error::TooLong;
            }
            return detail::is_zeros(rest.data(), rest.size()) ? Error::None
                                                              : Error::InvalidOptional;
        } else {
            if (E::is_fixed ? bytes.size() == E::size && detail::is_zeros(bytes.data(), E::size)
                            : bytes.empty()) {
                value.reset();
                return Error::None;
            }
            return read_value<E>(bytes, value.emplace(), levels);
        }
    }

    static Error write_json(JsonWriter& out, const Value& value) {
        if constexpr (E::is_optional) {
            out.put('[');
            if (value) {
                if (const Error error = E::write_json(out, *value); error != Error::None) {
                    return error;
                }
            }
            out.put(']');
            return Error::None;
        } else {
            if (!value) {
                out.raw("null");
                return Error::None;
            }
            return E::write_json(out, *value);
        }
    }

    static Error read_json(JsonReader& in, Value& value, int levels) {
        value.reset();
        if constexpr (E::is_optional) {
            return Elements<E>::read_json(in, [&](JsonReader& reader) {
                if (value) {
                    return Error::InvalidJson;
                }
                return read_json_value<E>(reader, value.emplace(), levels);
            });
        } else {
            if (in.null()) {
                return Error::None;
            }
            return read_json_value<E>(in, value.emplace(), levels);
        }
    }
};

/// A `box` of a value of `E`, which has the bytes and the JSON of the value.
///
/// # Note
/// - It takes the levels, and passes them on to the `E` if it takes them too.
template <typename E>
struct Boxed : E {
    using Value = Box<typename E::Value>;

    static constexpr bool takes_levels = true;

    static Error measure(const Value& value, std::size_t& len, int levels) {
        return measure_value<E>(*value, len, levels);
    }

    static std::uint8_t* write(const Value& value, std::uint8_t* out) {
        return E::write(*value, out);
    }

    static Error read_fixed(const std::uint8_t* p, Value& value, int levels) {
        return read_fixed_value<E>(p, *value, levels);
    }

    static Error read(Bytes bytes, Value& value, int levels) {
        return read_value<E>(bytes, *value, levels);
    }

    static Error write_json(JsonWriter& out, const Value& value) {
        return E::write_json(out, *value);
    }

    static Error read_json(JsonReader& in, Value& value, int levels) {
        return read_json_value<E>(in, *value, levels);
    }
};

} // namespace proto_packet::codec

PROTO_PACKET_ALLOW_DEPRECATED_END
