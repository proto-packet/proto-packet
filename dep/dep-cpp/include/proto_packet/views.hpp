#pragma once

#include <array>
#include <cstddef>
#include <cstdint>
#include <iterator>
#include <optional>
#include <ranges>
#include <span>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>

#include <proto_packet/big_int.hpp>
#include <proto_packet/codec/collections.hpp>
#include <proto_packet/codec/numbers.hpp>
#include <proto_packet/codec/scalars.hpp>
#include <proto_packet/codec/traits.hpp>
#include <proto_packet/detail/bytes.hpp>
#include <proto_packet/detail/deprecated.hpp>
#include <proto_packet/order.hpp>
#include <proto_packet/refs.hpp>
#include <proto_packet/types.hpp>

PROTO_PACKET_ALLOW_DEPRECATED_BEGIN

namespace proto_packet {

template <typename E>
class ListView;

template <typename E>
class SetView;

template <typename K, typename V>
class MapView;

} // namespace proto_packet

namespace proto_packet::codec {

/// Grants the runtime access to the value or the ref of a generated view.
struct ViewAccess {
    template <typename V>
    static const auto* native(const V& view) noexcept {
        return view.native_;
    }

    template <typename V>
    static const auto& encoded(const V& view) noexcept {
        return view.encoded_;
    }
};

/// How a shared view presents values of the codec `C`.
///
/// The default is a scalar whose view is its value.
template <typename C>
struct Views {
    using View = C::Value;

    static View from_native(const C::Value& value) noexcept {
        return value;
    }

    static View from_ref(const RefOf<C>& ref) noexcept {
        return ref;
    }
};

/// What a shared view gives for a value of the codec `C`.
template <typename C>
using ViewOf = Views<C>::View;

/// Gets a shared view of a native `value` of the codec `C`.
template <typename C>
ViewOf<C> view_native(const typename C::Value& value) noexcept {
    return Views<C>::from_native(value);
}

/// Gets a shared view of an encoded `ref` of the codec `C`.
template <typename C>
ViewOf<C> view_ref(const RefOf<C>& ref) noexcept {
    return Views<C>::from_ref(ref);
}

/// The views of a `string`, which are `std::string_view`.
template <>
struct Views<String> {
    using View = std::string_view;

    static View from_native(const std::string& value) noexcept {
        return value;
    }

    static View from_ref(std::string_view ref) noexcept {
        return ref;
    }
};

/// The views of a `bigint`, which are `BigIntRef`.
template <>
struct Views<BigIntCodec> {
    using View = BigIntRef;

    static View from_native(const BigInt& value) noexcept {
        return value;
    }

    static View from_ref(BigIntRef ref) noexcept {
        return ref;
    }
};

/// The views of a struct, a message or a variant `T`, which are its generated view.
template <typename T>
struct Views<Type<T>> {
    using View = Type<T>::View;

    static View from_native(const T& value) noexcept {
        return View(value);
    }

    static View from_ref(const RefOf<Type<T>>& ref) noexcept {
        return View(ref);
    }
};

/// The views of an option `option<E>`.
template <typename E>
struct Views<Option<E>> {
    using View = std::optional<ViewOf<E>>;

    static View from_native(const std::optional<typename E::Value>& value) noexcept {
        if (!value) {
            return std::nullopt;
        }
        return Views<E>::from_native(*value);
    }

    static View from_ref(const std::optional<RefOf<E>>& ref) noexcept {
        if (!ref) {
            return std::nullopt;
        }
        return Views<E>::from_ref(*ref);
    }
};

/// The views of a boxed value, which are those of its inner value.
template <typename E>
struct Views<Boxed<E>> {
    using View = ViewOf<E>;

    static View from_native(const Box<typename E::Value>& value) noexcept {
        return Views<E>::from_native(*value);
    }

    static View from_ref(const RefOf<E>& ref) noexcept {
        return Views<E>::from_ref(ref);
    }
};

/// The views of a list `[]E`.
///
/// A list of bytes is viewed as a span of bytes.
template <typename E>
struct Views<List<E>> {
    using View = std::conditional_t<E::is_byte, Bytes, ListView<E>>;

    static View from_native(const std::vector<typename E::Value>& value) noexcept {
        if constexpr (E::is_byte) {
            return value;
        } else {
            return ListView<E>(value);
        }
    }

    static View from_ref(const RefOf<List<E>>& ref) noexcept {
        if constexpr (E::is_byte) {
            return ref;
        } else {
            return ListView<E>(ref);
        }
    }
};

/// The views of an array `[N]E`.
///
/// An array of bytes is viewed as a fixed-size span of bytes.
template <typename E, std::size_t N>
struct Views<Array<E, N>> {
    using View = std::conditional_t<E::is_byte, std::span<const std::uint8_t, N>, ListView<E>>;

    static View from_native(const std::array<typename E::Value, N>& value) noexcept {
        if constexpr (E::is_byte) {
            return std::span<const std::uint8_t, N>(value);
        } else {
            return ListView<E>(value);
        }
    }

    static View from_ref(const RefOf<Array<E, N>>& ref) noexcept {
        if constexpr (E::is_byte) {
            return ref;
        } else {
            return ListView<E>(ref);
        }
    }
};

/// The views of a set `set<E>`.
template <typename E>
struct Views<SetCodec<E>> {
    using View = SetView<E>;

    static View from_native(const Set<typename E::Value>& value) noexcept {
        return SetView<E>(value);
    }

    static View from_ref(SetRef<E> ref) noexcept {
        return SetView<E>(ref);
    }
};

/// The views of a map `map<K, V>`.
template <typename K, typename V>
struct Views<MapCodec<K, V>> {
    using View = MapView<K, V>;

    static View from_native(const Map<typename K::Value, typename V::Value>& value) noexcept {
        return MapView<K, V>(value);
    }

    static View from_ref(MapRef<K, V> ref) noexcept {
        return MapView<K, V>(ref);
    }
};

} // namespace proto_packet::codec

namespace proto_packet {

/// A shared view of a native or encoded list or array of elements of the codec `E`.
///
/// A default view has no elements.
template <typename E>
class ListView {
public:
    using Value = E::Value;
    using iterator = RefIterator<ListView>;

    /// Creates a view of no elements.
    ListView() = default;

    /// Creates a view of the native `values`.
    ListView(const std::vector<Value>& values) noexcept
        : count_(values.size()) {
        if constexpr (E::is_bool) {
            bits_ = &values;
        } else {
            data_ = values.data();
        }
    }

    /// Creates a view of the native array `values`.
    template <std::size_t N>
    ListView(const std::array<Value, N>& values) noexcept
        : data_(values.data()), count_(N) {}

    /// Creates a view of the encoded `encoded` list.
    ListView(ListRef<E> encoded) noexcept
        : encoded_(encoded) {}

    /// Gets the number of elements.
    std::size_t size() const noexcept {
        if constexpr (E::is_bool) {
            if (bits_ != nullptr || data_ != nullptr) {
                return count_;
            }
        } else {
            if (data_ != nullptr) {
                return count_;
            }
        }
        return encoded_.size();
    }

    /// Checks if there are no elements.
    bool empty() const noexcept {
        return size() == 0;
    }

    /// Gets the element at the `index`, which is less than the size.
    codec::ViewOf<E> operator[](std::size_t index) const noexcept {
        if constexpr (E::is_bool) {
            if (bits_ != nullptr) {
                return (*bits_)[index];
            }
            if (data_ != nullptr) {
                return data_[index];
            }
            return encoded_[index];
        } else {
            if (data_ != nullptr) {
                return codec::view_native<E>(data_[index]);
            }
            return codec::view_ref<E>(encoded_[index]);
        }
    }

    /// Gets the first element.
    iterator begin() const noexcept {
        return {*this, 0};
    }

    /// Gets the end of the elements.
    iterator end() const noexcept {
        return {*this, size()};
    }

private:
    struct Empty {};
    using Bits = std::conditional_t<E::is_bool, const std::vector<bool>*, Empty>;

    [[no_unique_address]] Bits bits_{};
    const Value* data_ = nullptr;
    std::size_t count_ = 0;
    ListRef<E> encoded_;
};

/// A shared view of a native or encoded set of elements of the codec `E`.
///
/// A default view has no elements.
template <typename E>
class SetView {
public:
    using Value = E::Value;

    /// The type of a key to look up.
    using Key = codec::KeyOf<E>;

    /// A bidirectional iterator of the elements.
    class iterator {
    public:
        using value_type = codec::ViewOf<E>;
        using difference_type = std::ptrdiff_t;
        using iterator_concept = std::bidirectional_iterator_tag;
        using iterator_category = std::input_iterator_tag;

        /// Creates an iterator of no view, which can only be assigned.
        iterator() = default;

        /// Creates an iterator of a native set.
        explicit iterator(Set<Value>::const_iterator native) noexcept
            : is_native_(true), native_(native) {}

        /// Creates an iterator of an encoded set.
        explicit iterator(SetRef<E>::iterator encoded) noexcept
            : encoded_(encoded) {}

        value_type operator*() const noexcept {
            if (is_native_) {
                return codec::view_native<E>(*native_);
            }
            return codec::view_ref<E>(*encoded_);
        }

        iterator& operator++() noexcept {
            if (is_native_) {
                ++native_;
            } else {
                ++encoded_;
            }
            return *this;
        }

        iterator operator++(int) noexcept {
            iterator copy = *this;
            ++*this;
            return copy;
        }

        iterator& operator--() noexcept {
            if (is_native_) {
                --native_;
            } else {
                --encoded_;
            }
            return *this;
        }

        iterator operator--(int) noexcept {
            iterator copy = *this;
            --*this;
            return copy;
        }

        friend bool operator==(const iterator& a, const iterator& b) noexcept {
            if (a.is_native_ != b.is_native_) {
                return false;
            }
            return a.is_native_ ? a.native_ == b.native_ : a.encoded_ == b.encoded_;
        }

    private:
        bool is_native_ = false;
        Set<Value>::const_iterator native_{};
        SetRef<E>::iterator encoded_{};
    };

    /// Creates a view of no elements.
    SetView() = default;

    /// Creates a view of the native `values`.
    SetView(const Set<Value>& values) noexcept
        : native_(&values) {}

    /// Creates a view of the encoded `encoded` set.
    SetView(SetRef<E> encoded) noexcept
        : encoded_(encoded) {}

    /// Gets the number of elements.
    std::size_t size() const noexcept {
        return native_ != nullptr ? native_->size() : encoded_.size();
    }

    /// Checks if there are no elements.
    bool empty() const noexcept {
        return native_ != nullptr ? native_->empty() : encoded_.empty();
    }

    /// Gets the first element.
    iterator begin() const noexcept {
        if (native_ != nullptr) {
            return iterator(native_->begin());
        }
        return iterator(encoded_.begin());
    }

    /// Gets the end of the elements.
    iterator end() const noexcept {
        if (native_ != nullptr) {
            return iterator(native_->end());
        }
        return iterator(encoded_.end());
    }

    /// Gets the element that is the `key`, or the end if there is none.
    iterator find(const Key& key) const {
        if (native_ != nullptr) {
            return iterator(native_->find(key));
        }
        return iterator(encoded_.find(key));
    }

    /// Checks if an element is the `key`.
    bool contains(const Key& key) const {
        if (native_ != nullptr) {
            return native_->contains(key);
        }
        return encoded_.contains(key);
    }

private:
    const Set<Value>* native_ = nullptr;
    SetRef<E> encoded_;
};

/// A shared view of a native or encoded map of keys `K` and values `V`.
///
/// A default view has no entries.
template <typename K, typename V>
class MapView {
public:
    using KeyValue = K::Value;
    using MappedValue = V::Value;

    /// The type of a key to look up.
    using Key = codec::KeyOf<K>;

    /// A bidirectional iterator of the entries.
    class iterator {
    public:
        using value_type = std::pair<codec::ViewOf<K>, codec::ViewOf<V>>;
        using difference_type = std::ptrdiff_t;
        using iterator_concept = std::bidirectional_iterator_tag;
        using iterator_category = std::input_iterator_tag;

        /// Creates an iterator of no view, which can only be assigned.
        iterator() = default;

        /// Creates an iterator of a native map.
        explicit iterator(Map<KeyValue, MappedValue>::const_iterator native) noexcept
            : is_native_(true), native_(native) {}

        /// Creates an iterator of an encoded map.
        explicit iterator(MapRef<K, V>::iterator encoded) noexcept
            : encoded_(encoded) {}

        value_type operator*() const noexcept {
            if (is_native_) {
                return {codec::view_native<K>(native_->first),
                        codec::view_native<V>(native_->second)};
            }
            const auto entry = *encoded_;
            return {codec::view_ref<K>(entry.first), codec::view_ref<V>(entry.second)};
        }

        iterator& operator++() noexcept {
            if (is_native_) {
                ++native_;
            } else {
                ++encoded_;
            }
            return *this;
        }

        iterator operator++(int) noexcept {
            iterator copy = *this;
            ++*this;
            return copy;
        }

        iterator& operator--() noexcept {
            if (is_native_) {
                --native_;
            } else {
                --encoded_;
            }
            return *this;
        }

        iterator operator--(int) noexcept {
            iterator copy = *this;
            --*this;
            return copy;
        }

        friend bool operator==(const iterator& a, const iterator& b) noexcept {
            if (a.is_native_ != b.is_native_) {
                return false;
            }
            return a.is_native_ ? a.native_ == b.native_ : a.encoded_ == b.encoded_;
        }

    private:
        bool is_native_ = false;
        Map<KeyValue, MappedValue>::const_iterator native_{};
        MapRef<K, V>::iterator encoded_{};
    };

    /// Creates a view of no entries.
    MapView() = default;

    /// Creates a view of the native `values`.
    MapView(const Map<KeyValue, MappedValue>& values) noexcept
        : native_(&values) {}

    /// Creates a view of the encoded `encoded` map.
    MapView(MapRef<K, V> encoded) noexcept
        : encoded_(encoded) {}

    /// Gets the number of entries.
    std::size_t size() const noexcept {
        return native_ != nullptr ? native_->size() : encoded_.size();
    }

    /// Checks if there are no entries.
    bool empty() const noexcept {
        return native_ != nullptr ? native_->empty() : encoded_.empty();
    }

    /// Gets the first entry.
    iterator begin() const noexcept {
        if (native_ != nullptr) {
            return iterator(native_->begin());
        }
        return iterator(encoded_.begin());
    }

    /// Gets the end of the entries.
    iterator end() const noexcept {
        if (native_ != nullptr) {
            return iterator(native_->end());
        }
        return iterator(encoded_.end());
    }

    /// Gets the entry of the `key`, or the end if there is none.
    iterator find(const Key& key) const {
        if (native_ != nullptr) {
            return iterator(native_->find(key));
        }
        return iterator(encoded_.find(key));
    }

    /// Checks if there is an entry of the `key`.
    bool contains(const Key& key) const {
        if (native_ != nullptr) {
            return native_->contains(key);
        }
        return encoded_.contains(key);
    }

    /// Gets the value of the `key`, or `std::nullopt` if there is none.
    std::optional<codec::ViewOf<V>> get(const Key& key) const {
        if (native_ != nullptr) {
            const auto it = native_->find(key);
            if (it == native_->end()) {
                return std::nullopt;
            }
            return codec::view_native<V>(it->second);
        }
        const std::optional<codec::RefOf<V>> value = encoded_.get(key);
        if (!value) {
            return std::nullopt;
        }
        return codec::view_ref<V>(*value);
    }

private:
    const Map<KeyValue, MappedValue>* native_ = nullptr;
    MapRef<K, V> encoded_;
};

/// A shared view of the unknown fields of a native or encoded message.
///
/// A default view has no fields.
class UnknownFieldsView {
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

        /// Creates an iterator of native unknown fields.
        explicit iterator(UnknownFields::const_iterator native) noexcept
            : is_native_(true), native_(native) {}

        /// Creates an iterator of encoded unknown fields.
        explicit iterator(UnknownFieldsRef::iterator encoded) noexcept
            : encoded_(encoded) {}

        FieldRef operator*() const noexcept {
            if (is_native_) {
                return {.tag = native_->tag, .value = Bytes(native_->value)};
            }
            return *encoded_;
        }

        iterator& operator++() noexcept {
            if (is_native_) {
                ++native_;
            } else {
                ++encoded_;
            }
            return *this;
        }

        iterator operator++(int) noexcept {
            iterator copy = *this;
            ++*this;
            return copy;
        }

        friend bool operator==(const iterator& a, const iterator& b) noexcept {
            if (a.is_native_ != b.is_native_) {
                return false;
            }
            return a.is_native_ ? a.native_ == b.native_ : a.encoded_ == b.encoded_;
        }

    private:
        bool is_native_ = false;
        UnknownFields::const_iterator native_;
        UnknownFieldsRef::iterator encoded_;
    };

    /// Creates a view of no fields.
    UnknownFieldsView() = default;

    /// Creates a view of native unknown `fields`.
    UnknownFieldsView(const UnknownFields& fields) noexcept
        : native_(&fields) {}

    /// Creates a view of encoded unknown `fields`.
    UnknownFieldsView(UnknownFieldsRef fields) noexcept
        : encoded_(fields) {}

    /// Gets the number of fields.
    std::size_t size() const noexcept {
        return native_ != nullptr ? native_->size() : encoded_.size();
    }

    /// Checks if there are no fields.
    bool empty() const noexcept {
        return native_ != nullptr ? native_->empty() : encoded_.empty();
    }

    /// Gets the first field.
    iterator begin() const noexcept {
        if (native_ != nullptr) {
            return iterator(native_->begin());
        }
        return iterator(encoded_.begin());
    }

    /// Gets the end of the fields.
    iterator end() const noexcept {
        if (native_ != nullptr) {
            return iterator(native_->end());
        }
        return iterator(encoded_.end());
    }

    /// Gets the encoded value of the field with the `tag`, or `std::nullopt` if there is none.
    std::optional<Bytes> find(std::uint16_t tag) const noexcept {
        if (native_ != nullptr) {
            if (const UnknownField* const field = native_->find(tag); field != nullptr) {
                return Bytes(field->value);
            }
            return std::nullopt;
        }
        return encoded_.find(tag);
    }

private:
    const UnknownFields* native_ = nullptr;
    UnknownFieldsRef encoded_;
};

} // namespace proto_packet

// The views borrow values they don't own, so their iterators outlive them, as the standard allows.
namespace std::ranges { // NOLINT(bugprone-std-namespace-modification)

template <typename E>
inline constexpr bool enable_borrowed_range<proto_packet::ListView<E>> = true;

template <typename E>
inline constexpr bool enable_borrowed_range<proto_packet::SetView<E>> = true;

template <typename K, typename V>
inline constexpr bool enable_borrowed_range<proto_packet::MapView<K, V>> = true;

template <>
inline constexpr bool enable_borrowed_range<proto_packet::UnknownFieldsView> = true;

} // namespace std::ranges

PROTO_PACKET_ALLOW_DEPRECATED_END
