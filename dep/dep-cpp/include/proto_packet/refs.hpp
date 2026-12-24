#pragma once

#include <algorithm>
#include <bit>
#include <compare>
#include <cstddef>
#include <cstdint>
#include <iterator>
#include <limits>
#include <optional>
#include <ranges>
#include <span>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>

#include <proto_packet/big_int.hpp>
#include <proto_packet/codec/collections.hpp>
#include <proto_packet/codec/numbers.hpp>
#include <proto_packet/codec/scalars.hpp>
#include <proto_packet/codec/support.hpp>
#include <proto_packet/codec/traits.hpp>
#include <proto_packet/detail/bytes.hpp>
#include <proto_packet/detail/deprecated.hpp>
#include <proto_packet/error.hpp>
#include <proto_packet/order.hpp>

PROTO_PACKET_ALLOW_DEPRECATED_BEGIN

namespace proto_packet {

template <typename E>
class ListRef;

template <typename E>
class SetRef;

template <typename K, typename V>
class MapRef;

} // namespace proto_packet

namespace proto_packet::codec {

/// How a view reads the values of the codec `C` from their encoded bytes.
///
/// # Note
/// - `Ref` is what a view gives for a value: a scalar, or a view of its bytes.
/// - `validate(bytes, levels)` accepts exactly the bytes `C::read` accepts, without a value.
/// - `validate_fixed(p, levels)` does the same for a fixed-size value at `p`.
/// - `read(bytes)` views exactly the bytes of a value that were validated.
/// - The default is of a fixed-size scalar, whose `Ref` is its value.
template <typename C>
struct Refs {
    using Ref = C::Value;

    static Error validate(Bytes bytes, int levels) {
        typename C::Value value{};
        return read_value<C>(bytes, value, levels);
    }

    static Error validate_fixed(const std::uint8_t* p, int levels) {
        typename C::Value value{};
        return read_fixed_value<C>(p, value, levels);
    }

    static Ref read(Bytes bytes) noexcept {
        typename C::Value value{};
        static_cast<void>(read_fixed_value<C>(bytes.data(), value));
        return value;
    }
};

/// What a view gives for a value of the codec `C`.
template <typename C>
using RefOf = Refs<C>::Ref;

/// Checks that the `bytes` are exactly an encoded value of the codec `C`, as `C::read` does.
template <typename C>
Error check_value(Bytes bytes, int levels = max_levels) {
    return Refs<C>::validate(bytes, levels);
}

/// Checks the encoded value of the fixed-size codec `C` at `p`, as `C::read_fixed` does.
template <typename C>
Error check_fixed(const std::uint8_t* p, int levels = max_levels) {
    return Refs<C>::validate_fixed(p, levels);
}

/// Gets the view of the `bytes` of a value of the codec `C`, which were checked.
template <typename C>
RefOf<C> read_ref(Bytes bytes) noexcept {
    return Refs<C>::read(bytes);
}

/// Checks the bytes of a fixed-size value of the codec `C`, which are exactly its size.
template <typename C>
Error check_exact(Bytes bytes, int levels = max_levels) {
    if (bytes.size() < C::size) {
        return Error::TooShort;
    }
    if (bytes.size() > C::size) {
        return Error::TooLong;
    }
    return check_fixed<C>(bytes.data(), levels);
}

/// Checks an optional fixed-size field of a struct at `p`, which `is_present` if its bit is set.
template <typename C>
Error check_fixed_slot(const std::uint8_t* p, bool is_present, int levels = max_levels) {
    if (is_present) {
        return check_fixed<C>(p, levels);
    }
    return detail::is_zeros(p, C::size) ? Error::None : Error::InvalidOptional;
}

/// Checks an optional `bool` field of a struct, which `is_present` if its bit is set.
constexpr Error check_bit_slot(bool is_present, bool bit) noexcept {
    return !is_present && bit ? Error::InvalidOptional : Error::None;
}

/// Checks the next entry of the `entries` as a value of the codec `C`.
template <typename C>
Error check_entry(EntryReader& entries, int levels = max_levels) {
    Bytes entry;
    if (const Error error = entries.next(entry); error != Error::None) {
        return error;
    }
    return check_value<C>(entry, levels);
}

/// Checks the next entry of the `entries` as an optional field, which `is_present` by its bit.
template <typename C>
Error check_entry_slot(EntryReader& entries, bool is_present, int levels = max_levels) {
    Bytes entry;
    if (const Error error = entries.next(entry); error != Error::None) {
        return error;
    }
    if (is_present) {
        return check_value<C>(entry, levels);
    }
    return entry.empty() ? Error::None : Error::InvalidOptional;
}

/// Checks the tag number of a case a variant doesn't know, which can't be 0.
constexpr Error check_unknown_case(std::uint16_t tag) noexcept {
    return tag == 0 ? Error::InvalidVariant : Error::None;
}

/// Gets the entry at the `index` of the `count` entries of the `bytes`.
///
/// # Note
/// - The `bytes` start with the end list of the entries.
/// - The `bytes` were checked, so the ends are in order and in the bytes.
inline Bytes entry_at(Bytes bytes, std::size_t count, std::size_t index) noexcept {
    const std::uint8_t* const ends = bytes.data();
    const std::size_t start =
        index == 0 ? end_size * (count - 1) : detail::load_u32(ends + end_size * (index - 1));
    const std::size_t end =
        index + 1 < count ? detail::load_u32(bytes.data() + end_size * index) : bytes.size();
    return bytes.subspan(start, end - start);
}

/// Decodes the `bytes` of a value of the codec `C`, which were checked.
template <typename C>
C::Value decode_checked(Bytes bytes) {
    typename C::Value value{};
    static_cast<void>(read_value<C>(bytes, value));
    return value;
}

/// Checks the `bytes` of the bits of a list, which are a bitset.
inline Error check_bitset(Bytes bytes) noexcept {
    if (bytes.empty()) {
        return Error::None;
    }
    if (bytes.size() > (std::numeric_limits<std::size_t>::max)() / 8) {
        return Error::TooLarge;
    }
    const std::uint8_t last = bytes.back();
    return last == 0 || (bytes.size() == 1 && last == 1) ? Error::InvalidBitPadding : Error::None;
}

/// Checks the `bytes` of the `count` bits of an array.
inline Error check_bits(Bytes bytes, std::size_t count) noexcept {
    const std::size_t size = count / 8 + (count % 8 != 0 ? 1 : 0);
    if (bytes.size() != size) {
        return bytes.size() < size ? Error::TooShort : Error::TooLong;
    }
    if (count % 8 != 0 && bytes.back() >> (count % 8) != 0) {
        return Error::InvalidBitPadding;
    }
    return Error::None;
}

/// Checks the `bytes` of `count` elements of the codec `E` stored like an array.
template <typename E>
Error check_array(Bytes bytes, std::size_t count, int levels) {
    if constexpr (E::is_bool) {
        return check_bits(bytes, count);
    } else if constexpr (E::is_fixed) {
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
            if (const Error error = check_fixed<E>(bytes.data() + i * E::size, levels);
                error != Error::None) {
                return error;
            }
        }
        return Error::None;
    } else {
        return read_entries(bytes, count, [&](std::size_t, Bytes entry) {
            return check_value<E>(entry, levels);
        });
    }
}

/// Checks the `bytes` of a list of the elements of the codec `E`.
template <typename E>
Error check_list(Bytes bytes, int levels) {
    if (bytes.empty()) {
        return Error::None;
    }
    if constexpr (E::is_bool) {
        return check_bitset(bytes);
    } else if constexpr (E::is_fixed && E::size > 0) {
        if (bytes.size() % E::size != 0) {
            return Error::InvalidList;
        }
        return check_array<E>(bytes, bytes.size() / E::size, levels);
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
        return read_entries(rest, count, [&](std::size_t, Bytes entry) {
            return check_value<E>(entry, levels);
        });
    }
}

/// Checks if the views of the codec `E` are compared as they are: a string's and a `bigint`'s.
template <typename E>
inline constexpr bool is_view_key =
    std::is_same_v<RefOf<E>, std::string_view> || std::is_same_v<RefOf<E>, BigIntRef>;

/// The key a set or a map of the elements of the codec `E` is searched by: a view key is its view.
template <typename E>
using KeyOf = std::conditional_t<is_view_key<E>, RefOf<E>, typename E::Value>;

/// Compares the checked encoded values `a` and `b` of the codec `E`, in the order of the format.
///
/// # Note
/// - A value that isn't ordered by its bytes, a view key or a scalar is decoded to be compared.
template <typename E>
std::strong_ordering compare_bytes(Bytes a, Bytes b) {
    if constexpr (E::is_ordered_by_bytes) {
        return std::lexicographical_compare_three_way(a.begin(), a.end(), b.begin(), b.end());
    } else if constexpr (is_view_key<E>) {
        return read_ref<E>(a) <=> read_ref<E>(b);
    } else if constexpr (std::is_same_v<RefOf<E>, typename E::Value>) {
        return Order<typename E::Value>::compare(read_ref<E>(a), read_ref<E>(b));
    } else {
        return Order<typename E::Value>::compare(decode_checked<E>(a), decode_checked<E>(b));
    }
}

/// Compares the elements at `i` and `j` of the `elements`, in the order of the format.
template <typename E>
std::strong_ordering compare_at(const ListRef<E>& elements, std::size_t i, std::size_t j) {
    if constexpr (E::is_bool) {
        return Order<bool>::compare(elements[i], elements[j]);
    } else {
        return compare_bytes<E>(elements.element_bytes(i), elements.element_bytes(j));
    }
}

/// Checks that each of the `elements` is before the next, or fails with the `error`.
template <typename E>
Error check_increasing(const ListRef<E>& elements, Error error) {
    for (std::size_t i = 1; i < elements.size(); ++i) {
        if (compare_at(elements, i - 1, i) >= 0) {
            return error;
        }
    }
    return Error::None;
}

/// Searches the `elements`, which are in order, with `compare(i)` of the element at `i` and a key.
///
/// Returns the index of the element that is the key, or `std::nullopt` if there is none.
template <typename F>
std::optional<std::size_t> search_with(std::size_t size, F&& compare) {
    std::size_t low = 0;
    std::size_t high = size;
    while (low < high) {
        const std::size_t middle = low + (high - low) / 2;
        const std::strong_ordering order = compare(middle);
        if (order == 0) {
            return middle;
        }
        if (order < 0) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    return std::nullopt;
}

/// Searches the `elements`, which are in the order of the format, for the `key`.
///
/// Returns the index of the element, or `std::nullopt` if no element is the `key`.
///
/// # Note
/// - A key ordered by its bytes is encoded once, and a key that can't be encoded isn't there.
template <typename E>
std::optional<std::size_t> search(const ListRef<E>& elements, const KeyOf<E>& key) {
    if constexpr (E::is_ordered_by_bytes) {
        std::vector<std::uint8_t> encoded;
        if (encode_to<E>(key, encoded) != Error::None) {
            return std::nullopt;
        }
        return search_with(elements.size(), [&](std::size_t i) {
            const Bytes bytes = elements.element_bytes(i);
            return std::lexicographical_compare_three_way(bytes.begin(), bytes.end(),
                                                          encoded.begin(), encoded.end());
        });
    } else {
        return search_with(elements.size(), [&](std::size_t i) {
            if constexpr (is_view_key<E>) {
                return elements[i] <=> key;
            } else if constexpr (std::is_same_v<RefOf<E>, typename E::Value>) {
                return Order<typename E::Value>::compare(elements[i], key);
            } else {
                return Order<typename E::Value>::compare(
                    decode_checked<E>(elements.element_bytes(i)), key);
            }
        });
    }
}

/// The views of a list `[]E`: a list of bytes is a span of them.
template <typename E>
struct Refs<List<E>> {
    using Ref = std::conditional_t<E::is_byte, Bytes, ListRef<E>>;

    static Error validate(Bytes bytes, int levels) {
        return check_list<E>(bytes, levels);
    }

    static Ref read(Bytes bytes) noexcept {
        if constexpr (E::is_byte) {
            return bytes;
        } else {
            return ListRef<E>(detail::trusted, bytes);
        }
    }
};

/// The views of an array `[N]E`: an array of bytes is a span of them.
template <typename E, std::size_t N>
struct Refs<Array<E, N>> {
    using Ref = std::conditional_t<E::is_byte, std::span<const std::uint8_t, N>, ListRef<E>>;

    static Error validate(Bytes bytes, int levels) {
        return check_array<E>(bytes, N, levels);
    }

    static Error validate_fixed(const std::uint8_t* p, int levels) {
        return check_array<E>(Bytes(p, Array<E, N>::size), N, levels);
    }

    static Ref read(Bytes bytes) noexcept {
        if constexpr (E::is_byte) {
            return std::span<const std::uint8_t, N>(bytes.data(), N);
        } else {
            return ListRef<E>(detail::trusted, bytes, N);
        }
    }
};

/// The views of a set `set<E>`.
template <typename E>
struct Refs<SetCodec<E>> {
    using Ref = SetRef<E>;

    static Error validate(Bytes bytes, int levels) {
        if (const Error error = check_list<E>(bytes, levels); error != Error::None) {
            return error;
        }
        return check_increasing(ListRef<E>(detail::trusted, bytes), Error::InvalidSet);
    }

    static Ref read(Bytes bytes) noexcept {
        return SetRef<E>(detail::trusted, bytes);
    }
};

/// The views of a map `map<K, V>`.
template <typename K, typename V>
struct Refs<MapCodec<K, V>> {
    using Ref = MapRef<K, V>;

    static Error validate(Bytes bytes, int levels) {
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
        const Bytes key_bytes = bytes.subspan(4, keys_end - 4);
        if (const Error error = check_list<K>(key_bytes, levels); error != Error::None) {
            return error;
        }
        const ListRef<K> keys(detail::trusted, key_bytes);
        if (const Error error = check_increasing(keys, Error::InvalidMap); error != Error::None) {
            return error;
        }
        return check_array<V>(bytes.subspan(keys_end), keys.size(), levels);
    }

    static Ref read(Bytes bytes) noexcept {
        return MapRef<K, V>(detail::trusted, bytes);
    }
};

/// The views of an option `option<E>`, which are absent or the view of the value.
template <typename E>
struct Refs<Option<E>> {
    using Ref = std::optional<RefOf<E>>;

    static Error validate(Bytes bytes, int levels) {
        if constexpr (Option<E>::has_presence) {
            if (bytes.empty()) {
                return Error::TooShort;
            }
            const Bytes rest = bytes.subspan(1);
            if (bytes[0] == 1) {
                return check_value<E>(rest, levels);
            }
            if (bytes[0] != 0) {
                return Error::InvalidOptional;
            }
            if (rest.size() != (E::is_fixed ? E::size : 0)) {
                return rest.size() < E::size ? Error::TooShort : Error::TooLong;
            }
            return detail::is_zeros(rest.data(), rest.size()) ? Error::None
                                                              : Error::InvalidOptional;
        } else {
            if (is_absent(bytes)) {
                return Error::None;
            }
            return check_value<E>(bytes, levels);
        }
    }

    static Error validate_fixed(const std::uint8_t* p, int levels) {
        return validate(Bytes(p, Option<E>::size), levels);
    }

    static Ref read(Bytes bytes) noexcept {
        if constexpr (Option<E>::has_presence) {
            if (bytes[0] == 0) {
                return std::nullopt;
            }
            return read_ref<E>(bytes.subspan(1));
        } else {
            if (is_absent(bytes)) {
                return std::nullopt;
            }
            return read_ref<E>(bytes);
        }
    }

    /// Checks if the `bytes` of a value without a presence byte are of an absent value.
    static bool is_absent(Bytes bytes) noexcept {
        if constexpr (E::is_fixed) {
            return bytes.size() == E::size && detail::is_zeros(bytes.data(), E::size);
        } else {
            return bytes.empty();
        }
    }
};

/// The views of a boxed value, which are those of the value.
template <typename E>
struct Refs<Boxed<E>> : Refs<E> {};

/// The views of a struct, a message or a variant `T`, which are its generated ref.
template <typename T>
struct Refs<Type<T>> {
    using Ref = Type<T>::Ref;

    static Error validate(Bytes bytes, int levels) {
        return with_levels<Type<T>>(levels, [&](auto... left) {
            return Type<T>::validate(bytes, left...);
        });
    }

    static Error validate_fixed(const std::uint8_t* p, int levels) {
        return with_levels<Type<T>>(levels, [&](auto... left) {
            return Type<T>::validate_fixed(p, left...);
        });
    }

    static Ref read(Bytes bytes) noexcept {
        return Ref(detail::trusted, bytes);
    }
};

/// The views of a `string`, which are views of its text.
template <>
struct Refs<String> {
    using Ref = std::string_view;

    static Error validate(Bytes bytes, int) noexcept {
        return detail::is_utf8(bytes.data(), bytes.size()) ? Error::None : Error::InvalidUtf8;
    }

    static Ref read(Bytes bytes) noexcept {
        return {reinterpret_cast<const char*>(bytes.data()), bytes.size()};
    }
};

/// The views of a `bigint`, which are views of its bytes.
template <>
struct Refs<BigIntCodec> {
    using Ref = BigIntRef;

    static Error validate(Bytes bytes, int) noexcept {
        return BigIntRef::validate(bytes);
    }

    static Ref read(Bytes bytes) noexcept {
        return {detail::trusted, bytes};
    }
};

/// Reads the field with the `tag` of the checked `bytes` of a message, as a value of the codec `C`.
///
/// Returns `std::nullopt` if the message doesn't have the field.
template <typename C>
std::optional<RefOf<C>> read_field(Bytes bytes, std::uint16_t tag) noexcept;

/// Reads the value of the case with the `tag` of the checked `bytes` of a variant.
///
/// Returns `std::nullopt` if the variant has another case.
template <typename C>
std::optional<RefOf<C>> read_case(Bytes bytes, std::uint16_t tag) noexcept {
    if (detail::load_u16(bytes.data()) != tag) {
        return std::nullopt;
    }
    return read_ref<C>(bytes.subspan(2));
}

} // namespace proto_packet::codec

namespace proto_packet {

/// A random-access iterator of a view `V` of encoded elements, which gives each element by value.
template <typename V>
class RefIterator {
public:
    using value_type = std::remove_cvref_t<decltype(std::declval<const V&>()[0])>;
    using difference_type = std::ptrdiff_t;
    using iterator_concept = std::random_access_iterator_tag;
    using iterator_category = std::input_iterator_tag;

    /// Creates an iterator of no view, which can only be assigned.
    RefIterator() = default;

    /// Creates an iterator of the element at the `index` of the `view`.
    RefIterator(V view, std::size_t index) noexcept
        : view_(view), index_(index) {}

    value_type operator*() const noexcept {
        return view_[index_];
    }

    value_type operator[](difference_type n) const noexcept {
        return view_[index_ + static_cast<std::size_t>(n)];
    }

    RefIterator& operator++() noexcept {
        ++index_;
        return *this;
    }

    RefIterator operator++(int) noexcept {
        RefIterator copy = *this;
        ++index_;
        return copy;
    }

    RefIterator& operator--() noexcept {
        --index_;
        return *this;
    }

    RefIterator operator--(int) noexcept {
        RefIterator copy = *this;
        --index_;
        return copy;
    }

    RefIterator& operator+=(difference_type n) noexcept {
        index_ += static_cast<std::size_t>(n);
        return *this;
    }

    RefIterator& operator-=(difference_type n) noexcept {
        index_ -= static_cast<std::size_t>(n);
        return *this;
    }

    friend RefIterator operator+(RefIterator it, difference_type n) noexcept {
        return it += n;
    }

    friend RefIterator operator+(difference_type n, RefIterator it) noexcept {
        return it += n;
    }

    friend RefIterator operator-(RefIterator it, difference_type n) noexcept {
        return it -= n;
    }

    friend difference_type operator-(const RefIterator& a, const RefIterator& b) noexcept {
        return static_cast<difference_type>(a.index_) - static_cast<difference_type>(b.index_);
    }

    friend bool operator==(const RefIterator& a, const RefIterator& b) noexcept {
        return a.index_ == b.index_;
    }

    friend std::strong_ordering operator<=>(const RefIterator& a, const RefIterator& b) noexcept {
        return a.index_ <=> b.index_;
    }

private:
    V view_;
    std::size_t index_ = 0;
};

/// A view of encoded elements of the codec `E`: a list, an array, or the values of a map.
///
/// # Note
/// - An element is read when it is got, and the others aren't decoded.
/// - A `bool` element is a bit, fixed-size elements are back to back, and others are after ends.
/// - A default view has no elements.
template <typename E>
class ListRef {
public:
    using iterator = RefIterator<ListRef>;

    /// Creates a view of no elements.
    ListRef() = default;

    /// Creates a view of the checked `bytes` of a list.
    ListRef(detail::Trusted, Bytes bytes) noexcept {
        if (bytes.empty()) {
            return;
        }
        if constexpr (E::is_bool) {
            const auto top = static_cast<std::size_t>(7 - std::countl_zero(bytes.back()));
            elements_ = bytes;
            count_ = 8 * (bytes.size() - 1) + top;
        } else if constexpr (E::is_fixed && E::size > 0) {
            elements_ = bytes;
            count_ = bytes.size() / E::size;
        } else {
            elements_ = bytes.subspan(4);
            count_ = detail::load_u32(bytes.data());
            has_ends_ = true;
        }
    }

    /// Creates a view of the checked `bytes` of `count` elements stored like an array.
    ListRef(detail::Trusted, Bytes bytes, std::size_t count) noexcept
        : elements_(bytes), count_(count), has_ends_(!E::is_fixed) {}

    /// Gets the number of elements.
    std::size_t size() const noexcept {
        return count_;
    }

    /// Checks if there are no elements.
    bool empty() const noexcept {
        return count_ == 0;
    }

    /// Gets the element at the `index`, which is less than the size.
    codec::RefOf<E> operator[](std::size_t index) const noexcept {
        if constexpr (E::is_bool) {
            return (elements_[index / 8] >> (index % 8) & 1) != 0;
        } else {
            return codec::read_ref<E>(element_bytes(index));
        }
    }

    /// Gets the first element.
    iterator begin() const noexcept {
        return {*this, 0};
    }

    /// Gets the end of the elements.
    iterator end() const noexcept {
        return {*this, count_};
    }

    /// Gets the encoded bytes of the element at the `index`, which isn't a bit.
    Bytes element_bytes(std::size_t index) const noexcept {
        if (has_ends_) {
            return codec::entry_at(elements_, count_, index);
        }
        return elements_.subspan(index * E::size, E::size);
    }

private:
    Bytes elements_;
    std::size_t count_ = 0;
    bool has_ends_ = false;
};

/// A view of an encoded set of the elements of the codec `E`, which are in the order of the format.
///
/// # Note
/// - A lookup is a binary search, which reads the elements it compares.
/// - A default view has no elements.
template <typename E>
class SetRef {
public:
    using iterator = RefIterator<SetRef>;

    /// The type of a key to look up. (ex: `std::string_view` for a set of strings)
    using Key = codec::KeyOf<E>;

    /// Creates a view of no elements.
    SetRef() = default;

    /// Creates a view of the checked `bytes` of a set.
    SetRef(detail::Trusted, Bytes bytes) noexcept
        : elements_(detail::trusted, bytes) {}

    /// Gets the number of elements.
    std::size_t size() const noexcept {
        return elements_.size();
    }

    /// Checks if there are no elements.
    bool empty() const noexcept {
        return elements_.empty();
    }

    /// Gets the element at the `index`, which is less than the size.
    codec::RefOf<E> operator[](std::size_t index) const noexcept {
        return elements_[index];
    }

    /// Gets the first element.
    iterator begin() const noexcept {
        return {*this, 0};
    }

    /// Gets the end of the elements.
    iterator end() const noexcept {
        return {*this, size()};
    }

    /// Gets the element that is the `key`, or the end if there is none.
    iterator find(const Key& key) const {
        return {*this, codec::search(elements_, key).value_or(size())};
    }

    /// Checks if an element is the `key`.
    bool contains(const Key& key) const {
        return codec::search(elements_, key).has_value();
    }

    /// Gets the view of the elements.
    ListRef<E> elements() const noexcept {
        return elements_;
    }

private:
    ListRef<E> elements_;
};

/// A view of an encoded map of the keys of the codec `K` and the values of the codec `V`.
///
/// # Note
/// - The keys are in the order of the format, and a lookup is a binary search of them.
/// - An entry is a pair of the view of its key and the view of its value.
/// - A default view has no entries.
template <typename K, typename V>
class MapRef {
public:
    using iterator = RefIterator<MapRef>;

    /// The type of a key to look up. (ex: `std::string_view` for a map of strings)
    using Key = codec::KeyOf<K>;

    /// Creates a view of no entries.
    MapRef() = default;

    /// Creates a view of the checked `bytes` of a map.
    MapRef(detail::Trusted, Bytes bytes) noexcept {
        if (bytes.empty()) {
            return;
        }
        const std::size_t keys_end = detail::load_u32(bytes.data());
        keys_ = ListRef<K>(detail::trusted, bytes.subspan(4, keys_end - 4));
        values_ = ListRef<V>(detail::trusted, bytes.subspan(keys_end), keys_.size());
    }

    /// Gets the number of entries.
    std::size_t size() const noexcept {
        return keys_.size();
    }

    /// Checks if there are no entries.
    bool empty() const noexcept {
        return keys_.empty();
    }

    /// Gets the entry at the `index`, which is less than the size.
    std::pair<codec::RefOf<K>, codec::RefOf<V>> operator[](std::size_t index) const noexcept {
        return {keys_[index], values_[index]};
    }

    /// Gets the first entry.
    iterator begin() const noexcept {
        return {*this, 0};
    }

    /// Gets the end of the entries.
    iterator end() const noexcept {
        return {*this, size()};
    }

    /// Gets the entry of the `key`, or the end if there is none.
    iterator find(const Key& key) const {
        return {*this, codec::search(keys_, key).value_or(size())};
    }

    /// Checks if there is an entry of the `key`.
    bool contains(const Key& key) const {
        return codec::search(keys_, key).has_value();
    }

    /// Gets the value of the `key`, or `std::nullopt` if there is none.
    std::optional<codec::RefOf<V>> get(const Key& key) const {
        const std::optional<std::size_t> index = codec::search(keys_, key);
        if (!index) {
            return std::nullopt;
        }
        return values_[*index];
    }

    /// Gets the view of the keys.
    ListRef<K> keys() const noexcept {
        return keys_;
    }

    /// Gets the view of the values.
    ListRef<V> values() const noexcept {
        return values_;
    }

private:
    ListRef<K> keys_;
    ListRef<V> values_;
};

/// A field of an encoded message: its tag number and its encoded value.
struct FieldRef {
    /// The tag number.
    std::uint16_t tag = 0;

    /// The encoded value.
    Bytes value;
};

/// A view of the fields of an encoded message, in the order of their tag numbers.
///
/// # Note
/// - A default view has no fields.
class MessageRef {
public:
    using iterator = RefIterator<MessageRef>;

    /// Creates a view of no fields.
    MessageRef() = default;

    /// Creates a view of the checked `bytes` of a message.
    MessageRef(detail::Trusted, Bytes bytes) noexcept
        : bytes_(bytes) {}

    /// Gets the number of fields.
    std::size_t size() const noexcept {
        if (bytes_.empty()) {
            return 0;
        }
        return static_cast<std::size_t>(std::popcount(bits())) + high();
    }

    /// Checks if there are no fields.
    bool empty() const noexcept {
        return bytes_.empty();
    }

    /// Gets the field at the `index`, which is less than the size.
    FieldRef operator[](std::size_t index) const noexcept {
        std::uint64_t bits = this->bits();
        const auto low = static_cast<std::size_t>(std::popcount(bits));
        std::uint16_t tag = 0;
        if (index < low) {
            for (std::size_t i = 0; i < index; ++i) {
                bits &= bits - 1;
            }
            tag = static_cast<std::uint16_t>(std::countr_zero(bits) + 1);
        } else {
            tag = detail::load_u16(bytes_.data() + codec::high_tags_offset + 2 * (index - low));
        }
        return {.tag = tag, .value = codec::entry_at(entries(), low + high(), index)};
    }

    /// Gets the first field.
    iterator begin() const noexcept {
        return {*this, 0};
    }

    /// Gets the end of the fields.
    iterator end() const noexcept {
        return {*this, size()};
    }

    /// Gets the encoded value of the field with the `tag`, or `std::nullopt` if there is none.
    std::optional<Bytes> find(std::uint16_t tag) const noexcept {
        if (bytes_.empty() || tag == 0) {
            return std::nullopt;
        }
        const std::uint64_t bits = this->bits();
        const auto low = static_cast<std::size_t>(std::popcount(bits));
        std::size_t index = 0;
        if (codec::is_bit_tag(tag)) {
            const std::uint64_t bit = std::uint64_t{1} << (tag - 1);
            if ((bits & bit) == 0) {
                return std::nullopt;
            }
            index = static_cast<std::size_t>(std::popcount(bits & (bit - 1)));
        } else {
            std::size_t first = 0;
            std::size_t last = high();
            while (first < last) {
                const std::size_t middle = first + (last - first) / 2;
                if (high_tag(middle) < tag) {
                    first = middle + 1;
                } else {
                    last = middle;
                }
            }
            if (first == high() || high_tag(first) != tag) {
                return std::nullopt;
            }
            index = low + first;
        }
        return codec::entry_at(entries(), low + high(), index);
    }

private:
    /// Gets the number of the tags after the tag bits.
    std::size_t high() const noexcept {
        return detail::load_u16(bytes_.data());
    }

    /// Gets the tag bits.
    std::uint64_t bits() const noexcept {
        return detail::load_u64(bytes_.data() + 2);
    }

    /// Gets the tag at the `index` of the tags after the tag bits.
    std::uint16_t high_tag(std::size_t index) const noexcept {
        return detail::load_u16(bytes_.data() + codec::high_tags_offset + 2 * index);
    }

    /// Gets the end list and the values.
    Bytes entries() const noexcept {
        return bytes_.subspan(codec::high_tags_offset + 2 * high());
    }

    Bytes bytes_;
};

/// A view of the fields of an encoded message that its type doesn't know.
///
/// # Note
/// - A default view has no fields.
class UnknownFieldsRef {
public:
    /// A forward iterator of the fields.
    class iterator {
    public:
        using value_type = FieldRef;
        using difference_type = std::ptrdiff_t;
        using iterator_concept = std::forward_iterator_tag;
        using iterator_category = std::input_iterator_tag;

        /// Creates an iterator of no view, which can only be assigned.
        iterator() = default;

        /// Creates an iterator of the first field from the `index` of the `fields`.
        iterator(const UnknownFieldsRef& fields, std::size_t index) noexcept
            : message_(fields.message_), known_(fields.known_), index_(index) {
            skip();
        }

        FieldRef operator*() const noexcept {
            return message_[index_];
        }

        iterator& operator++() noexcept {
            ++index_;
            skip();
            return *this;
        }

        iterator operator++(int) noexcept {
            iterator copy = *this;
            ++*this;
            return copy;
        }

        friend bool operator==(const iterator& a, const iterator& b) noexcept {
            return a.index_ == b.index_;
        }

    private:
        /// Skips the fields the type knows.
        void skip() noexcept {
            while (index_ < message_.size() && codec::has_tag(known_, message_[index_].tag)) {
                ++index_;
            }
        }

        MessageRef message_;
        std::span<const std::uint16_t> known_;
        std::size_t index_ = 0;
    };

    /// Creates a view of no fields.
    UnknownFieldsRef() = default;

    /// Creates a view of the fields of the `message` without the `known` tags, from smallest.
    UnknownFieldsRef(MessageRef message, std::span<const std::uint16_t> known) noexcept
        : message_(message), known_(known) {}

    /// Gets the number of fields.
    std::size_t size() const noexcept {
        std::size_t size = 0;
        for (auto it = begin(); it != end(); ++it) {
            ++size;
        }
        return size;
    }

    /// Checks if there are no fields.
    bool empty() const noexcept {
        return begin() == end();
    }

    /// Gets the first field.
    iterator begin() const noexcept {
        return {*this, 0};
    }

    /// Gets the end of the fields.
    iterator end() const noexcept {
        return {*this, message_.size()};
    }

    /// Gets the encoded value of the field with the `tag`, or `std::nullopt` if there is none.
    std::optional<Bytes> find(std::uint16_t tag) const noexcept {
        if (codec::has_tag(known_, tag)) {
            return std::nullopt;
        }
        return message_.find(tag);
    }

private:
    MessageRef message_;
    std::span<const std::uint16_t> known_;
};

} // namespace proto_packet

namespace proto_packet::codec {

template <typename C>
std::optional<RefOf<C>> read_field(Bytes bytes, std::uint16_t tag) noexcept {
    const std::optional<Bytes> field = MessageRef(detail::trusted, bytes).find(tag);
    if (!field) {
        return std::nullopt;
    }
    return read_ref<C>(*field);
}

} // namespace proto_packet::codec

// The refs view bytes they don't own, so their iterators outlive them, as the standard allows.
namespace std::ranges { // NOLINT(bugprone-std-namespace-modification)

template <typename E>
inline constexpr bool enable_borrowed_range<proto_packet::ListRef<E>> = true;

template <typename E>
inline constexpr bool enable_borrowed_range<proto_packet::SetRef<E>> = true;

template <typename K, typename V>
inline constexpr bool enable_borrowed_range<proto_packet::MapRef<K, V>> = true;

template <>
inline constexpr bool enable_borrowed_range<proto_packet::MessageRef> = true;

template <>
inline constexpr bool enable_borrowed_range<proto_packet::UnknownFieldsRef> = true;

} // namespace std::ranges

PROTO_PACKET_ALLOW_DEPRECATED_END
