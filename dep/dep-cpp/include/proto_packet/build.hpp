#pragma once

#include <array>
#include <concepts>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <functional>
#include <limits>
#include <new>
#include <optional>
#include <ranges>
#include <span>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>

#include <proto_packet/codec/collections.hpp>
#include <proto_packet/codec/scalars.hpp>
#include <proto_packet/codec/support.hpp>
#include <proto_packet/codec/traits.hpp>
#include <proto_packet/detail/bytes.hpp>
#include <proto_packet/detail/deprecated.hpp>
#include <proto_packet/error.hpp>
#include <proto_packet/refs.hpp>
#include <proto_packet/result.hpp>

PROTO_PACKET_ALLOW_DEPRECATED_BEGIN

namespace proto_packet::build {

/// A function that visits a source `S`, which it refers to without owning it.
template <typename S>
class Visit {
public:
    /// Creates a visit of the `function`, which outlives the visit.
    template <typename F>
    explicit Visit(const F& function) noexcept
        : function_(&function), call_([](const void* f, const S& source) {
              return (*static_cast<const F*>(f))(source);
          }) {}

    /// Visits the `source`.
    Error operator()(const S& source) const {
        return call_(function_, source);
    }

private:
    const void* function_;
    Error (*call_)(const void*, const S&);
};

/// Checks if a range of the type `R` is held as a copy: a small range that borrows its elements.
///
/// # Note
/// - A range aligned past `std::max_align_t` isn't copied. (ex: an array of `f128`)
template <typename R>
inline constexpr bool is_held_by_copy =
    std::ranges::borrowed_range<R> && std::is_trivially_copyable_v<std::remove_cvref_t<R>> &&
    sizeof(std::remove_cvref_t<R>) <= 4 * sizeof(void*) &&
    alignof(std::remove_cvref_t<R>) <= alignof(std::max_align_t);

/// A range of the type `R` that can be held: a range it reads more than once, which outlives the
/// holder or is held as a copy.
template <typename R>
concept HeldRange = std::ranges::forward_range<const std::remove_reference_t<R>> &&
                    (std::is_lvalue_reference_v<R> || is_held_by_copy<R>);

/// The type of the elements of a range of the type `R`, as it is read.
template <typename R>
using HeldElement = std::ranges::range_reference_t<const std::remove_reference_t<R>>;

/// A range of the program whose elements are encoded, each mapped to a source `S`.
///
/// # Note
/// - It refers to the range, or holds a copy of a small range that borrows its elements.
/// - It holds a copy of the function, which is small & trivially copyable.
/// - The function is called each time the elements are measured or written.
template <typename S>
class Range {
public:
    /// The most bytes of the range & the function it holds.
    static constexpr std::size_t capacity = 6 * sizeof(void*);

    /// Creates a range of no elements.
    Range() = default;

    /// Creates a range of the elements of the `range`, each mapped with the `map` function.
    template <HeldRange R, typename F>
    Range(R&& range, F map) {
        using Held = std::conditional_t<is_held_by_copy<R>, std::remove_cvref_t<R>,
                                        const std::remove_reference_t<R>*>;
        struct State {
            Held range;
            F map;
        };
        static_assert(std::is_trivially_copyable_v<State> && sizeof(State) <= capacity &&
                          alignof(State) <= alignof(std::max_align_t),
                      "the function must be small & trivially copyable");
        if constexpr (is_held_by_copy<R>) {
            ::new (static_cast<void*>(state_.data())) State{range, map};
        } else {
            ::new (static_cast<void*>(state_.data())) State{&range, map};
        }
        size_ = static_cast<std::size_t>(std::ranges::distance(range));
        each_ = [](const Storage& state, Visit<S> visit) {
            const State& held = *std::launder(reinterpret_cast<const State*>(state.data()));
            const auto& elements = [&]() -> const auto& {
                if constexpr (is_held_by_copy<R>) {
                    return held.range;
                } else {
                    return *held.range;
                }
            }();
            for (auto&& element : elements) {
                if (const Error error = visit(std::invoke(held.map, element));
                    error != Error::None) {
                    return error;
                }
            }
            return Error::None;
        };
    }

    /// Gets the number of elements.
    std::size_t size() const noexcept {
        return size_;
    }

    /// Checks if there are no elements.
    bool empty() const noexcept {
        return size_ == 0;
    }

    /// Visits the source of each element with `visit(source)`, until it fails.
    template <typename V>
    Error for_each(const V& visit) const {
        if (each_ == nullptr) {
            return Error::None;
        }
        return each_(state_, Visit<S>(visit));
    }

private:
    using Storage = std::array<std::byte, capacity>;

    alignas(std::max_align_t) Storage state_{};
    std::size_t size_ = 0;
    Error (*each_)(const Storage&, Visit<S>) = nullptr;
};

/// The `std::identity` of a range whose elements are their own sources.
inline constexpr std::identity same{};

/// A list to encode, from a range of the program: each element is a source `S` of an element.
///
/// # Note
/// - A range of sources converts to a list. (ex: a `std::vector<std::uint32_t>`)
/// - A range of other elements is mapped to sources with [List::mapped].
/// - The range outlives the list, unless it is a small range that borrows its elements.
template <typename S>
class List {
public:
    /// Creates a list of no elements.
    List() = default;

    /// Creates a list of the elements of the `range`, which are sources.
    template <HeldRange R>
        requires std::convertible_to<HeldElement<R>, S>
    List(R&& range) // NOLINT(google-explicit-constructor)
        : range_(std::forward<R>(range), same) {}

    /// Creates a list of the elements of the `range`, each mapped to its source by the `map`.
    template <HeldRange R, typename F>
    static List mapped(R&& range, F map) {
        List list;
        list.range_ = Range<S>(std::forward<R>(range), map);
        return list;
    }

    /// Gets the number of elements.
    std::size_t size() const noexcept {
        return range_.size();
    }

    /// Checks if there are no elements.
    bool empty() const noexcept {
        return range_.empty();
    }

    /// Visits the source of each element with `visit(source)`, until it fails.
    template <typename V>
    Error for_each(const V& visit) const {
        return range_.for_each(visit);
    }

private:
    Range<S> range_;
};

/// A set to encode, from a range of the program: each element is a source `S` of an element.
///
/// # Note
/// - The elements are in the order of the format, or the set can't be encoded.
/// - The order is checked as the set is measured, by encoding each element on its own.
template <typename S>
class Set {
public:
    /// Creates a set of no elements.
    Set() = default;

    /// Creates a set of the elements of the `range`, which are sources.
    template <HeldRange R>
        requires std::convertible_to<HeldElement<R>, S>
    Set(R&& range) // NOLINT(google-explicit-constructor)
        : range_(std::forward<R>(range), same) {}

    /// Creates a set of the elements of the `range`, each mapped to its source by the `map`.
    template <HeldRange R, typename F>
    static Set mapped(R&& range, F map) {
        Set set;
        set.range_ = Range<S>(std::forward<R>(range), map);
        return set;
    }

    /// Gets the number of elements.
    std::size_t size() const noexcept {
        return range_.size();
    }

    /// Checks if there are no elements.
    bool empty() const noexcept {
        return range_.empty();
    }

    /// Visits the source of each element with `visit(source)`, until it fails.
    template <typename V>
    Error for_each(const V& visit) const {
        return range_.for_each(visit);
    }

private:
    Range<S> range_;
};

/// A map to encode, from a range of the program: each entry is a pair of the sources `K` & `V`.
///
/// # Note
/// - The keys are in the order of the format, or the map can't be encoded.
/// - The order is checked as the map is measured, by encoding each key on its own.
template <typename K, typename V>
class Map {
public:
    /// Creates a map of no entries.
    Map() = default;

    /// Creates a map of the entries of the `range`, which are pairs of sources. (ex: a `std::map`)
    template <HeldRange R>
        requires std::convertible_to<HeldElement<R>, std::pair<K, V>>
    Map(R&& range) // NOLINT(google-explicit-constructor)
        : range_(std::forward<R>(range), same) {}

    /// Creates a map of the entries of the `range`, each mapped to a pair of sources by the `map`.
    template <HeldRange R, typename F>
    static Map mapped(R&& range, F map) {
        Map result;
        result.range_ = Range<std::pair<K, V>>(std::forward<R>(range), map);
        return result;
    }

    /// Gets the number of entries.
    std::size_t size() const noexcept {
        return range_.size();
    }

    /// Checks if there are no entries.
    bool empty() const noexcept {
        return range_.empty();
    }

    /// Visits the pair of sources of each entry with `visit(entry)`, until it fails.
    template <typename F>
    Error for_each(const F& visit) const {
        return range_.for_each(visit);
    }

private:
    Range<std::pair<K, V>> range_;
};

} // namespace proto_packet::build

namespace proto_packet::codec {

/// Checks if the type `T` is a `std::reference_wrapper`, which a builder holds a boxed builder in.
template <typename T>
inline constexpr bool is_reference_wrapper = false;

template <typename T>
inline constexpr bool is_reference_wrapper<std::reference_wrapper<T>> = true;

/// Checks if the type `R` is a list, a set or a map of the builders, which visits its sources.
template <typename R>
inline constexpr bool is_built = false;

template <typename S>
inline constexpr bool is_built<build::List<S>> = true;

template <typename S>
inline constexpr bool is_built<build::Set<S>> = true;

template <typename K, typename V>
inline constexpr bool is_built<build::Map<K, V>> = true;

/// Checks if the source `S` is an encoded form of a value of the codec `C`: its ref, or a buf.
template <typename C, typename S>
concept EncodedSource =
    requires(const RefOf<C>& ref) {
        { ref.bytes() } -> std::same_as<Bytes>;
    } && (std::is_same_v<S, RefOf<C>> || requires(const S& source) {
        { source.as_ref() } -> std::same_as<RefOf<C>>;
    });

/// The checked encoding of a value, which is a source of it that is written as it is.
///
/// # Note
/// - It is for the runtime, which writes a field again from the encodings of its elements.
struct Encoded {
    /// The encoded bytes.
    Bytes bytes;
};

/// Gets the encoded bytes of the encoded `source` of a value of the codec `C`.
template <typename C, typename S>
Bytes source_bytes(const S& source) noexcept {
    if constexpr (std::is_same_v<S, Encoded>) {
        return source.bytes;
    } else if constexpr (std::is_same_v<S, RefOf<C>>) {
        return source.bytes();
    } else {
        return source.as_ref().bytes();
    }
}

/// Encodes the sources of a value of the codec `C` that aren't the value. (see [measure_source])
template <typename C>
struct Sources;

/// Adds the length of the `source` of a value of the codec `C` to `len`, & checks it.
///
/// # Note
/// - A source is the value, its builder, its ref or a buf, & the sources of what it holds.
/// - A ref or a buf is checked again only when it is nested, since it can be out of levels.
/// - A ref or a buf of a type that doesn't take the levels only has its most levels checked.
/// - An [Encoded] value was checked where it was read, so it isn't checked again.
template <typename C, typename S>
Error measure_source(const S& source, std::size_t& len, int levels = max_levels) {
    if constexpr (std::is_same_v<S, typename C::Value>) {
        return measure_value<C>(source, len, levels);
    } else if constexpr (std::is_same_v<S, Encoded>) {
        len += source.bytes.size();
        return Error::None;
    } else if constexpr (EncodedSource<C, S>) {
        const Bytes bytes = source_bytes<C>(source);
        len += bytes.size();
        if constexpr (C::takes_levels) {
            return levels < max_levels ? check_value<C>(bytes, levels) : Error::None;
        } else {
            return check_levels<C>(levels);
        }
    } else {
        return Sources<C>::measure(source, len, levels);
    }
}

/// Writes the checked `source` of a value of the codec `C` to `out`. Returns the end of it.
///
/// # Note
/// - The viewed bytes of a source are moved, as a setter can write a field from a view of itself.
template <typename C, typename S>
std::uint8_t* write_source(const S& source, std::uint8_t* out) {
    if constexpr (std::is_same_v<S, typename C::Value>) {
        return C::write(source, out);
    } else if constexpr (std::is_same_v<S, Encoded> || EncodedSource<C, S>) {
        const Bytes bytes = source_bytes<C>(source);
        if (!bytes.empty()) {
            std::memmove(out, bytes.data(), bytes.size());
        }
        return out + bytes.size();
    } else {
        return Sources<C>::write(source, out);
    }
}

/// Adds the length of the source of an optional field of a struct to `len`.
///
/// # Note
/// - The field has a presence bit, so an absent one is zeros if it has a fixed size.
template <typename C, typename S>
Error measure_slot_source(const std::optional<S>& source, std::size_t& len,
                          int levels = max_levels) {
    if (source) {
        return measure_source<C>(*source, len, levels);
    }
    len += C::is_fixed ? C::size : 0;
    return Error::None;
}

/// Writes the source of an optional field of a struct. Returns its end. (see [measure_slot_source])
template <typename C, typename S>
std::uint8_t* write_slot_source(const std::optional<S>& source, std::uint8_t* out) {
    if (source) {
        return write_source<C>(*source, out);
    }
    if constexpr (C::is_fixed && C::size > 0) {
        std::memset(out, 0, C::size);
    }
    return out + (C::is_fixed ? C::size : 0);
}

/// Gets the number of the `elements`: a range, or a list, a set or a map of a builder.
template <typename R>
std::size_t count_of(const R& elements) {
    if constexpr (is_built<R>) {
        return elements.size();
    } else {
        return static_cast<std::size_t>(std::ranges::distance(elements));
    }
}

/// Visits each of the `elements` with `visit(element)`, until it fails.
template <typename R, typename F>
Error each(const R& elements, const F& visit) {
    if constexpr (is_built<R>) {
        return elements.for_each(visit);
    } else {
        for (const auto& element : elements) {
            if (const Error error = visit(element); error != Error::None) {
                return error;
            }
        }
        return Error::None;
    }
}

/// Adds the length of the `elements` of the codec `E` to `len`, as a list if it `is_list`.
///
/// # Note
/// - The `project` function gets the source of an element. (ex: the key of an entry)
template <typename E, typename R, typename P>
Error measure_elements(const R& elements, const P& project, bool is_list, std::size_t& len,
                       int levels) {
    const std::size_t count = count_of(elements);
    if (count == 0) {
        return Error::None;
    }
    if constexpr (E::is_bool) {
        const std::size_t size =
            is_list ? Elements<E>::bitset_size(count) : Elements<E>::bits_size(count);
        if (size > std::numeric_limits<std::size_t>::max() - len) {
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
        const std::size_t limit = has_ends ? max_size : std::numeric_limits<std::size_t>::max();
        const Error error = each(elements, [&](const auto& element) {
            std::size_t item = 0;
            if (const Error item_error = measure_source<E>(project(element), item, levels);
                item_error != Error::None) {
                return item_error;
            }
            if (item > limit - total) {
                return Error::TooLarge;
            }
            total += item;
            return Error::None;
        });
        if (error != Error::None) {
            return error;
        }
        if (total > std::numeric_limits<std::size_t>::max() - len) {
            return Error::TooLarge;
        }
        len += total;
        return Error::None;
    }
}

/// Writes the checked `elements` of the codec `E`, as a list if it `is_list`. Returns the end.
template <typename E, typename R, typename P>
std::uint8_t* write_elements(const R& elements, const P& project, bool is_list,
                             std::uint8_t* out) {
    const std::size_t count = count_of(elements);
    if (count == 0) {
        return out;
    }
    if constexpr (E::is_bool) {
        const std::size_t size =
            is_list ? Elements<E>::bitset_size(count) : Elements<E>::bits_size(count);
        std::memset(out, 0, size);
        std::size_t i = 0;
        static_cast<void>(each(elements, [&](const auto& element) {
            const bool bit = project(element);
            out[i / 8] = static_cast<std::uint8_t>(out[i / 8] | (bit ? 1U : 0U) << (i % 8));
            ++i;
            return Error::None;
        }));
        if (is_list) {
            out[count / 8] = static_cast<std::uint8_t>(out[count / 8] | 1U << (count % 8));
        }
        return out + size;
    } else if (E::is_fixed && (E::size > 0 || !is_list)) {
        static_cast<void>(each(elements, [&](const auto& element) {
            out = write_source<E>(project(element), out);
            return Error::None;
        }));
        return out;
    } else {
        if (is_list) {
            out = detail::store_size(out, count);
        }
        EntryWriter entries(out, count);
        static_cast<void>(each(elements, [&](const auto& element) {
            entries.end(write_source<E>(project(element), entries.out()));
            return Error::None;
        }));
        return entries.out();
    }
}

/// Checks that each of the `elements` of the codec `E` is before the next, else fails with `error`.
///
/// # Note
/// - Each element is encoded on its own, & compared with the one before it.
template <typename E, typename R, typename P>
Error check_order(const R& elements, const P& project, Error error, int levels) {
    std::vector<std::uint8_t> previous;
    std::vector<std::uint8_t> current;
    bool is_first = true;
    return each(elements, [&](const auto& element) {
        std::size_t len = 0;
        if (const Error failed = measure_source<E>(project(element), len, levels);
            failed != Error::None) {
            return failed;
        }
        current.resize(len);
        write_source<E>(project(element), current.data());
        if (!is_first && compare_bytes<E>(previous, current) >= 0) {
            return error;
        }
        is_first = false;
        previous.swap(current);
        return Error::None;
    });
}

/// The function that gets the key of an entry of a map.
inline constexpr auto key_of = [](const auto& entry) -> const auto& {
    return entry.first;
};

/// The function that gets the value of an entry of a map.
inline constexpr auto value_of = [](const auto& entry) -> const auto& {
    return entry.second;
};

/// The sources of a scalar, a struct, a message or a variant: the value, or its builder.
template <typename C>
struct Sources {
    template <typename S>
    static Error measure(const S& source, std::size_t& len, int levels) {
        return measure_value<C>(source, len, levels);
    }

    template <typename S>
    static std::uint8_t* write(const S& source, std::uint8_t* out) {
        return C::write(source, out);
    }
};

/// The sources of a `string`: any text, which is viewed.
template <>
struct Sources<String> {
    static Error measure(std::string_view source, std::size_t& len, int) noexcept {
        len += source.size();
        return detail::is_utf8(source) ? Error::None : Error::InvalidUtf8;
    }

    static std::uint8_t* write(std::string_view source, std::uint8_t* out) noexcept {
        if (!source.empty()) {
            std::memmove(out, source.data(), source.size());
        }
        return out + source.size();
    }
};

/// The sources of an option: an optional source of its value.
template <typename E>
struct Sources<Option<E>> {
    template <typename S>
    static Error measure(const std::optional<S>& source, std::size_t& len, int levels) {
        len += Option<E>::has_presence ? 1 : 0;
        if (!source) {
            len += E::is_fixed ? E::size : 0;
            return Error::None;
        }
        return measure_source<E>(*source, len, levels);
    }

    template <typename S>
    static std::uint8_t* write(const std::optional<S>& source, std::uint8_t* out) {
        if constexpr (Option<E>::has_presence) {
            *out++ = source ? 1 : 0;
        }
        if (source) {
            return write_source<E>(*source, out);
        }
        if constexpr (E::is_fixed) {
            std::memset(out, 0, E::size);
        }
        return out + E::size;
    }
};

/// The sources of a boxed value: a source of the value, or a reference to its builder.
template <typename E>
struct Sources<Boxed<E>> {
    template <typename S>
    static Error measure(const S& source, std::size_t& len, int levels) {
        if constexpr (is_reference_wrapper<S>) {
            return measure_source<E>(source.get(), len, levels);
        } else {
            return measure_source<E>(source, len, levels);
        }
    }

    template <typename S>
    static std::uint8_t* write(const S& source, std::uint8_t* out) {
        if constexpr (is_reference_wrapper<S>) {
            return write_source<E>(source.get(), out);
        } else {
            return write_source<E>(source, out);
        }
    }
};

/// Checks if the source `S` of elements of the codec `E` is their bytes, which are copied.
template <typename E, typename S>
concept ByteSource =
    E::is_byte && std::ranges::contiguous_range<const S> && std::ranges::sized_range<const S> &&
    std::is_same_v<std::ranges::range_value_t<const S>, std::uint8_t>;

/// Copies the bytes of the `source` to `out`, which they can overlap. Returns the end of them.
template <typename S>
std::uint8_t* copy_bytes(const S& source, std::uint8_t* out) noexcept {
    const auto size = static_cast<std::size_t>(std::ranges::size(source));
    if (size > 0) {
        std::memmove(out, std::ranges::data(source), size);
    }
    return out + size;
}

/// The sources of a list: a range of the sources of its elements, or a [build::List].
template <typename E>
struct Sources<List<E>> {
    template <typename S>
    static Error measure(const S& source, std::size_t& len, int levels) {
        if constexpr (ByteSource<E, S>) {
            len += static_cast<std::size_t>(std::ranges::size(source));
            return Error::None;
        } else {
            return measure_elements<E>(source, build::same, true, len, levels);
        }
    }

    template <typename S>
    static std::uint8_t* write(const S& source, std::uint8_t* out) {
        if constexpr (ByteSource<E, S>) {
            return copy_bytes(source, out);
        } else {
            return write_elements<E>(source, build::same, true, out);
        }
    }
};

/// The sources of an array: a range of the sources of its elements, such as a span.
///
/// # Note
/// - A range of another number of elements fails with [Error::TooShort] or [Error::TooLong].
template <typename E, std::size_t N>
struct Sources<Array<E, N>> {
    template <typename S>
    static Error measure(const S& source, std::size_t& len, int levels) {
        if (const std::size_t count = count_of(source); count != N) {
            return count < N ? Error::TooShort : Error::TooLong;
        }
        if constexpr (ByteSource<E, S>) {
            len += N;
            return Error::None;
        } else {
            return measure_elements<E>(source, build::same, false, len, levels);
        }
    }

    template <typename S>
    static std::uint8_t* write(const S& source, std::uint8_t* out) {
        if constexpr (ByteSource<E, S>) {
            return copy_bytes(source, out);
        } else {
            return write_elements<E>(source, build::same, false, out);
        }
    }
};

/// The sources of a set: a [build::Set] of the sources of its elements, in order.
template <typename E>
struct Sources<SetCodec<E>> {
    template <typename S>
    static Error measure(const S& source, std::size_t& len, int levels) {
        if (const Error error = check_order<E>(source, build::same, Error::InvalidSet, levels);
            error != Error::None) {
            return error;
        }
        return measure_elements<E>(source, build::same, true, len, levels);
    }

    template <typename S>
    static std::uint8_t* write(const S& source, std::uint8_t* out) {
        return write_elements<E>(source, build::same, true, out);
    }
};

/// The sources of a map: a [build::Map] of the sources of its entries, in the order of the keys.
template <typename K, typename V>
struct Sources<MapCodec<K, V>> {
    template <typename S>
    static Error measure(const S& source, std::size_t& len, int levels) {
        if (count_of(source) == 0) {
            return Error::None;
        }
        if (const Error error = check_order<K>(source, key_of, Error::InvalidMap, levels);
            error != Error::None) {
            return error;
        }
        std::size_t keys = 0;
        if (const Error error = measure_elements<K>(source, key_of, true, keys, levels);
            error != Error::None) {
            return error;
        }
        if (keys > max_size - 4) {
            return Error::TooLarge;
        }
        len += 4 + keys;
        return measure_elements<V>(source, value_of, false, len, levels);
    }

    template <typename S>
    static std::uint8_t* write(const S& source, std::uint8_t* out) {
        if (count_of(source) == 0) {
            return out;
        }
        std::uint8_t* const start = out;
        out = write_elements<K>(source, key_of, true, out + 4);
        detail::store_size(start, static_cast<std::size_t>(out - start));
        return write_elements<V>(source, value_of, false, out);
    }
};

} // namespace proto_packet::codec

namespace proto_packet::build {

/// Gets the length of the encoded `source` of a value of the generated type `T`.
///
/// # Note
/// - A source is the native value, its builder, its ref or a buf.
///
/// # Errors
/// - The `source` can't be encoded. (see [proto_packet::encode])
template <typename T, typename S>
Result<std::size_t> encoded_len(const S& source) {
    std::size_t len = 0;
    if (const Error error = codec::measure_source<codec::Type<T>>(source, len, codec::max_levels);
        error != Error::None) {
        return error;
    }
    return len;
}

/// Encodes the `source` of a value of the generated type `T` to the `bytes`, which it replaces.
///
/// # Errors
/// - The `source` can't be encoded. (see [proto_packet::encode])
template <typename T, typename S>
Error encode(const S& source, std::vector<std::uint8_t>& bytes) {
    std::size_t len = 0;
    if (const Error error = codec::measure_source<codec::Type<T>>(source, len, codec::max_levels);
        error != Error::None) {
        return error;
    }
    bytes.resize(len);
    codec::write_source<codec::Type<T>>(source, bytes.data());
    return Error::None;
}

/// Encodes the `source` of a value of the generated type `T`.
///
/// # Errors
/// - The `source` can't be encoded. (see [proto_packet::encode])
template <typename T, typename S>
Result<std::vector<std::uint8_t>> encode(const S& source) {
    Result<std::vector<std::uint8_t>> result(std::in_place);
    result.fail(encode<T>(source, *result));
    return result;
}

/// Encodes the `source` of a value of the generated type `T` to the start of the `target`.
///
/// Returns the encoded length. Nothing is written when it fails.
///
/// # Errors
/// - The `source` can't be encoded. (see [proto_packet::encode])
/// - The `target` is shorter than the encoded length.
template <typename T, typename S>
Result<std::size_t> encode_to(const S& source, std::span<std::uint8_t> target) {
    std::size_t len = 0;
    if (const Error error = codec::measure_source<codec::Type<T>>(source, len, codec::max_levels);
        error != Error::None) {
        return error;
    }
    if (len > target.size()) {
        return Error::TooShort;
    }
    codec::write_source<codec::Type<T>>(source, target.data());
    return len;
}

} // namespace proto_packet::build

PROTO_PACKET_ALLOW_DEPRECATED_END
