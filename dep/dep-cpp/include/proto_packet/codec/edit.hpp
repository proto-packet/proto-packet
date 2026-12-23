#pragma once

#include <array>
#include <compare>
#include <cstddef>
#include <cstdint>
#include <optional>
#include <ranges>
#include <span>
#include <type_traits>
#include <utility>
#include <vector>

#include <proto_packet/build.hpp>
#include <proto_packet/codec/collections.hpp>
#include <proto_packet/codec/forms.hpp>
#include <proto_packet/codec/traits.hpp>
#include <proto_packet/detail/bytes.hpp>
#include <proto_packet/error.hpp>
#include <proto_packet/order.hpp>
#include <proto_packet/refs.hpp>
#include <proto_packet/result.hpp>
#include <proto_packet/types.hpp>

namespace proto_packet::codec {

/// The elements of a list, an array or a set of the codec `C`.
///
/// # Note
/// - `Element` is the codec of the elements, and `is_list` tells how they are stored.
/// - `view(bytes)` views the elements of the checked `bytes`.
template <typename C>
struct ElementsOf;

template <typename E>
struct ElementsOf<List<E>> {
    using Element = E;

    static constexpr bool is_list = true;

    static ListRef<E> view(Bytes bytes) noexcept {
        return {detail::trusted, bytes};
    }
};

template <typename E, std::size_t N>
struct ElementsOf<Array<E, N>> {
    using Element = E;

    static constexpr bool is_list = false;

    /// The number of elements.
    static constexpr std::size_t count = N;

    static ListRef<E> view(Bytes bytes) noexcept {
        return {detail::trusted, bytes, N};
    }
};

template <typename E>
struct ElementsOf<SetCodec<E>> : ElementsOf<List<E>> {};

template <typename E>
struct ElementsOf<Boxed<E>> : ElementsOf<E> {};

/// The entries of a map of the codec `C`: `Key` and `Value` are the codecs of its keys and values.
template <typename C>
struct EntriesOf;

template <typename K, typename V>
struct EntriesOf<MapCodec<K, V>> {
    using Key = K;
    using Value = V;
};

template <typename E>
struct EntriesOf<Boxed<E>> : EntriesOf<E> {};

/// A field in the tail of the bytes of a struct, whose elements are set.
///
/// # Note
/// - The field is the entry at the `index` of the `count` entries at the `offset`.
/// - An optional field has the presence bit of the `mask` of the byte at `bit_offset`.
/// - It refers to the bytes, which outlive it.
class TailField {
public:
    /// Creates the field of the `bytes`. (see [TailField])
    TailField(std::vector<std::uint8_t>& bytes, std::size_t offset, std::size_t count,
              std::size_t index, std::size_t bit_offset = 0, unsigned mask = 0) noexcept
        : bytes_(&bytes), offset_(offset), count_(count), index_(index), bit_offset_(bit_offset),
          mask_(mask) {}

    /// Gets the encoded value, or `std::nullopt` if the field is absent.
    std::optional<Bytes> get() const noexcept {
        if (mask_ != 0 && ((*bytes_)[bit_offset_] & mask_) == 0) {
            return std::nullopt;
        }
        return entry_at(Bytes(*bytes_).subspan(offset_), count_, index_);
    }

    /// Sets the field to the `encoded` value of the codec `C`, so it is present.
    template <typename C>
    Error set(Bytes encoded) const {
        return set_entry<C>(*bytes_, offset_, count_, index_, Encoded{encoded}, bit_offset_, mask_);
    }

private:
    std::vector<std::uint8_t>* bytes_;
    std::size_t offset_;
    std::size_t count_;
    std::size_t index_;
    std::size_t bit_offset_;
    unsigned mask_;
};

/// A field of the bytes of a message, whose elements are set.
///
/// # Note
/// - It refers to the bytes, which outlive it.
class MessageField {
public:
    /// Creates the field with the `tag` of the `bytes`.
    MessageField(std::vector<std::uint8_t>& bytes, std::uint16_t tag) noexcept
        : bytes_(&bytes), tag_(tag) {}

    /// Gets the encoded value, or `std::nullopt` if the field is absent.
    std::optional<Bytes> get() const noexcept {
        return MessageRef(detail::trusted, *bytes_).find(tag_);
    }

    /// Sets the field to the `encoded` value of the codec `C`, so it is present.
    template <typename C>
    Error set(Bytes encoded) const {
        return set_field<C>(*bytes_, tag_, Encoded{encoded});
    }

private:
    std::vector<std::uint8_t>* bytes_;
    std::uint16_t tag_;
};

/// Encodes the `source` of an element of the codec `E` to the `bytes`, which it replaces.
///
/// # Note
/// - The element is in a field of a value that nothing holds, so it has the levels of a field.
template <typename E, typename S>
Error encode_element(const S& source, std::vector<std::uint8_t>& bytes) {
    std::size_t len = 0;
    if (const Error error = measure_source<E>(source, len, field_levels); error != Error::None) {
        return error;
    }
    bytes.resize(len);
    write_source<E>(source, bytes.data());
    return Error::None;
}

/// Gets the element at the `index` of the checked `elements` as a source: its encoding, or its bit.
template <typename E>
auto element_source(const ListRef<E>& elements, std::size_t index) noexcept {
    if constexpr (E::is_bool) {
        return elements[index];
    } else {
        return Encoded{elements.element_bytes(index)};
    }
}

/// Gets the checked encoded `element` of the codec `E` as a source: its encoding, or its bit.
template <typename E>
auto encoded_source(Bytes element) noexcept {
    if constexpr (E::is_bool) {
        return element[0] != 0;
    } else {
        return Encoded{element};
    }
}

/// Encodes the `count` elements of the codec `E` to the `bytes`, as a list if it `is_list`.
///
/// # Note
/// - The source of the element at `i` is `element(i)`. (see [element_source])
template <typename E, typename F>
Error encode_elements(std::size_t count, const F& element, bool is_list,
                      std::vector<std::uint8_t>& bytes) {
    const auto elements = std::views::iota(std::size_t{0}, count) | std::views::transform(element);
    std::size_t len = 0;
    if (const Error error = measure_elements<E>(elements, build::same, is_list, len, field_levels);
        error != Error::None) {
        return error;
    }
    bytes.resize(len);
    write_elements<E>(elements, build::same, is_list, bytes.data());
    return Error::None;
}

/// Encodes the `count` entries of a map of the codecs `K` and `V` to the `bytes`.
///
/// # Note
/// - The sources of the entry at `i` are `key(i)` and `value(i)`. (see [element_source])
/// - A map of no entries is no bytes.
template <typename K, typename V, typename FK, typename FV>
Error encode_entries(std::size_t count, const FK& key, const FV& value,
                     std::vector<std::uint8_t>& bytes) {
    bytes.clear();
    if (count == 0) {
        return Error::None;
    }
    const auto keys = std::views::iota(std::size_t{0}, count) | std::views::transform(key);
    const auto values = std::views::iota(std::size_t{0}, count) | std::views::transform(value);
    std::size_t keys_len = 0;
    if (const Error error = measure_elements<K>(keys, build::same, true, keys_len, field_levels);
        error != Error::None) {
        return error;
    }
    if (keys_len > max_size - 4) {
        return Error::TooLarge;
    }
    std::size_t len = 4 + keys_len;
    if (const Error error = measure_elements<V>(values, build::same, false, len, field_levels);
        error != Error::None) {
        return error;
    }
    bytes.resize(len);
    std::uint8_t* const start = bytes.data();
    std::uint8_t* const end = write_elements<K>(keys, build::same, true, start + 4);
    detail::store_size(start, static_cast<std::size_t>(end - start));
    write_elements<V>(values, build::same, false, end);
    return Error::None;
}

/// Compares the element at the `index` of the checked `elements` with the encoded `key`.
template <typename E>
std::strong_ordering compare_element(const ListRef<E>& elements, std::size_t index, Bytes key) {
    if constexpr (E::is_bool) {
        return Order<bool>::compare(elements[index], key[0] != 0);
    } else {
        return compare_bytes<E>(elements.element_bytes(index), key);
    }
}

/// Finds the encoded `key` in the `elements`, which are in the order of the format.
///
/// Returns the index of the key and `true`, or where the key would go and `false`.
template <typename E>
std::pair<std::size_t, bool> find_encoded(const ListRef<E>& elements, Bytes key) {
    std::size_t low = 0;
    std::size_t high = elements.size();
    while (low < high) {
        const std::size_t middle = low + (high - low) / 2;
        const std::strong_ordering order = compare_element(elements, middle, key);
        if (order == 0) {
            return {middle, true};
        }
        if (order < 0) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    return {low, false};
}

/// Sets the element at the `index` of the list or the array `field` of the codec `C`.
///
/// # Note
/// - The field is written again, with the encodings of its other elements.
/// - An absent field has no elements, and nothing changes when it fails.
///
/// # Errors
/// - The `index` is past the last element, or the field is absent.
/// - The `value` can't be encoded, or the field would be too large.
template <typename C, typename F, typename S>
Error set_element(const F& field, std::size_t index, const S& value) {
    using E = ElementsOf<C>::Element;
    const std::optional<Bytes> bytes = field.get();
    if (!bytes) {
        return Error::IndexOutOfRange;
    }
    const ListRef<E> elements = ElementsOf<C>::view(*bytes);
    if (index >= elements.size()) {
        return Error::IndexOutOfRange;
    }
    std::vector<std::uint8_t> element;
    if (const Error error = encode_element<E>(value, element); error != Error::None) {
        return error;
    }
    std::vector<std::uint8_t> encoded;
    const auto source = [&](std::size_t i) {
        return i == index ? encoded_source<E>(element) : element_source(elements, i);
    };
    if (const Error error = encode_elements<E>(elements.size(), source, ElementsOf<C>::is_list,
                                               encoded);
        error != Error::None) {
        return error;
    }
    return field.template set<C>(encoded);
}

/// Adds the `value` to the set `field` of the codec `C`, in the order of the format.
///
/// Returns `false` if the `value` is in the set, which then doesn't change.
///
/// # Note
/// - An absent field gets its first element, and nothing changes when it fails.
///
/// # Errors
/// - The `value` can't be encoded, or the field would be too large.
template <typename C, typename F, typename S>
Result<bool> add_element(const F& field, const S& value) {
    using E = ElementsOf<C>::Element;
    std::vector<std::uint8_t> element;
    if (const Error error = encode_element<E>(value, element); error != Error::None) {
        return error;
    }
    const ListRef<E> elements = ElementsOf<C>::view(field.get().value_or(Bytes()));
    const std::pair<std::size_t, bool> found = find_encoded(elements, element);
    if (found.second) {
        return false;
    }
    const std::size_t index = found.first;
    std::vector<std::uint8_t> encoded;
    const auto source = [&](std::size_t i) {
        if (i == index) {
            return encoded_source<E>(element);
        }
        return element_source(elements, i < index ? i : i - 1);
    };
    if (const Error error = encode_elements<E>(elements.size() + 1, source, true, encoded);
        error != Error::None) {
        return error;
    }
    if (const Error error = field.template set<C>(encoded); error != Error::None) {
        return error;
    }
    return true;
}

/// Removes the `value` from the set `field` of the codec `C`.
///
/// Returns `false` if the `value` isn't in the set, as a `value` that can't be encoded isn't.
///
/// # Note
/// - The last element leaves an empty set, and nothing changes when it fails.
///
/// # Errors
/// - The field can't be written again.
template <typename C, typename F, typename S>
Result<bool> remove_element(const F& field, const S& value) {
    using E = ElementsOf<C>::Element;
    std::vector<std::uint8_t> element;
    if (encode_element<E>(value, element) != Error::None) {
        return false;
    }
    const ListRef<E> elements = ElementsOf<C>::view(field.get().value_or(Bytes()));
    const std::pair<std::size_t, bool> found = find_encoded(elements, element);
    if (!found.second) {
        return false;
    }
    const std::size_t index = found.first;
    std::vector<std::uint8_t> encoded;
    const auto source = [&](std::size_t i) {
        return element_source(elements, i < index ? i : i + 1);
    };
    if (const Error error = encode_elements<E>(elements.size() - 1, source, true, encoded);
        error != Error::None) {
        return error;
    }
    if (const Error error = field.template set<C>(encoded); error != Error::None) {
        return error;
    }
    return true;
}

/// Sets the `value` of the `key` of the map `field` of the codec `C`.
///
/// # Note
/// - A key that isn't in the map is added in the order of the format.
/// - An absent field gets its first entry, and nothing changes when it fails.
///
/// # Errors
/// - The `key` or the `value` can't be encoded, or the field would be too large.
template <typename C, typename F, typename Q, typename S>
Error set_map_entry(const F& field, const Q& key, const S& value) {
    using K = EntriesOf<C>::Key;
    using V = EntriesOf<C>::Value;
    std::vector<std::uint8_t> key_bytes;
    if (const Error error = encode_element<K>(key, key_bytes); error != Error::None) {
        return error;
    }
    std::vector<std::uint8_t> value_bytes;
    if (const Error error = encode_element<V>(value, value_bytes); error != Error::None) {
        return error;
    }
    const MapRef<K, V> map(detail::trusted, field.get().value_or(Bytes()));
    const ListRef<K> keys = map.keys();
    const ListRef<V> values = map.values();
    const std::pair<std::size_t, bool> found = find_encoded(keys, key_bytes);
    const std::size_t index = found.first;
    const bool is_new = !found.second;
    const auto old = [&](std::size_t i) {
        return is_new && i > index ? i - 1 : i;
    };
    const auto key_source = [&](std::size_t i) {
        return i == index ? encoded_source<K>(key_bytes) : element_source(keys, old(i));
    };
    const auto value_source = [&](std::size_t i) {
        return i == index ? encoded_source<V>(value_bytes) : element_source(values, old(i));
    };
    std::vector<std::uint8_t> encoded;
    if (const Error error = encode_entries<K, V>(keys.size() + (is_new ? 1 : 0), key_source,
                                                 value_source, encoded);
        error != Error::None) {
        return error;
    }
    return field.template set<C>(encoded);
}

/// Removes the entry of the `key` from the map `field` of the codec `C`.
///
/// Returns `false` if the `key` isn't in the map, as a `key` that can't be encoded isn't.
///
/// # Note
/// - The last entry leaves an empty map, and nothing changes when it fails.
///
/// # Errors
/// - The field can't be written again.
template <typename C, typename F, typename Q>
Result<bool> remove_map_entry(const F& field, const Q& key) {
    using K = EntriesOf<C>::Key;
    using V = EntriesOf<C>::Value;
    std::vector<std::uint8_t> key_bytes;
    if (encode_element<K>(key, key_bytes) != Error::None) {
        return false;
    }
    const MapRef<K, V> map(detail::trusted, field.get().value_or(Bytes()));
    const ListRef<K> keys = map.keys();
    const ListRef<V> values = map.values();
    const std::pair<std::size_t, bool> found = find_encoded(keys, key_bytes);
    if (!found.second) {
        return false;
    }
    const std::size_t index = found.first;
    const auto old = [&](std::size_t i) {
        return i < index ? i : i + 1;
    };
    const auto key_source = [&](std::size_t i) {
        return element_source(keys, old(i));
    };
    const auto value_source = [&](std::size_t i) {
        return element_source(values, old(i));
    };
    std::vector<std::uint8_t> encoded;
    if (const Error error =
            encode_entries<K, V>(keys.size() - 1, key_source, value_source, encoded);
        error != Error::None) {
        return error;
    }
    if (const Error error = field.template set<C>(encoded); error != Error::None) {
        return error;
    }
    return true;
}

/// Sets the element at the `index` of the array of the codec `C` at the `offset` of the `bytes` of
/// a struct, in place.
///
/// # Note
/// - An optional array has the presence bit of the `mask` of the byte at `bit_offset`.
/// - An absent array has no elements, and nothing is written when it fails.
///
/// # Errors
/// - The `index` is past the last element, or the array is absent.
/// - The `value` can't be encoded.
template <typename C, typename S>
Error set_array_element(std::span<std::uint8_t> bytes, std::size_t offset, std::size_t index,
                        const S& value, std::size_t bit_offset = 0, unsigned mask = 0) {
    using E = ElementsOf<C>::Element;
    if (index >= ElementsOf<C>::count || (mask != 0 && (bytes[bit_offset] & mask) == 0)) {
        return Error::IndexOutOfRange;
    }
    std::size_t len = 0;
    if (const Error error = measure_source<E>(value, len, field_levels); error != Error::None) {
        return error;
    }
    if constexpr (E::is_bool) {
        std::uint8_t bit = 0;
        write_source<E>(value, &bit);
        set_bits(bytes, offset + index / 8, 1U << (index % 8), bit != 0);
    } else {
        write_source<E>(value, bytes.data() + offset + index * E::size);
    }
    return Error::None;
}

/// Sets the native `target` of a value of the codec `C` to the `source`.
///
/// # Note
/// - The `target` is the value, or an optional one.
/// - The `source` is checked like encoding, and any source but the value is encoded and decoded.
/// - The value is in a field of a struct, so it has the levels of a field.
/// - Nothing changes when it fails.
template <typename C, typename T, typename S>
Error assign_source(T& target, const S& source) {
    std::size_t len = 0;
    if (const Error error = measure_source<C>(source, len, field_levels); error != Error::None) {
        return error;
    }
    if constexpr (std::is_same_v<S, typename C::Value>) {
        target = source;
    } else {
        std::vector<std::uint8_t> bytes(len);
        write_source<C>(source, bytes.data());
        typename C::Value value{};
        if (const Error error = read_value<C>(bytes, value, field_levels); error != Error::None) {
            return error;
        }
        target = std::move(value);
    }
    return Error::None;
}

/// Gets the elements of the native `array`.
template <typename T, std::size_t N>
std::array<T, N>* native_elements(std::array<T, N>& array) noexcept {
    return &array;
}

/// Gets the elements of the native array in the `box`.
template <typename T>
auto native_elements(Box<T>& box) noexcept -> decltype(native_elements(*box)) {
    return native_elements(*box);
}

/// Gets the elements of the optional native array `value`, or null if it is absent.
template <typename T>
auto native_elements(std::optional<T>& value) noexcept -> decltype(native_elements(*value)) {
    return value ? native_elements(*value) : nullptr;
}

/// Sets the element at the `index` of the native array `field` of the codec `C` to the `value`.
///
/// # Note
/// - The `field` is the array, or an optional or a boxed one, and an absent one has no elements.
/// - The `value` is set like [assign_source].
///
/// # Errors
/// - The `index` is past the last element, or the array is absent.
/// - The `value` can't be encoded.
template <typename C, typename A, typename S>
Error set_native_element(A& field, std::size_t index, const S& value) {
    auto* const elements = native_elements(field);
    if (elements == nullptr || index >= elements->size()) {
        return Error::IndexOutOfRange;
    }
    return assign_source<typename ElementsOf<C>::Element>((*elements)[index], value);
}

} // namespace proto_packet::codec
