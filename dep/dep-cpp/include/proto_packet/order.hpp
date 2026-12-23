#pragma once

#include <array>
#include <cmath>
#include <compare>
#include <cstddef>
#include <map>
#include <optional>
#include <set>
#include <string_view>
#include <tuple>
#include <utility>
#include <vector>

#include <proto_packet/big_int.hpp>
#include <proto_packet/types.hpp>

namespace proto_packet {

/// The order and the equality of the values of the type `T`, which are those of the format.
///
/// # Note
/// - A type with no specialization has its own `<=>` and `==`. (ex: an integer or a struct)
template <typename T>
struct Order {
    /// Compares the values `a` and `b`.
    static std::strong_ordering compare(const T& a, const T& b) {
        return a <=> b;
    }

    /// Checks if the values `a` and `b` are equal.
    static bool equal(const T& a, const T& b) {
        return a == b;
    }
};

/// Compares the values `a` and `b`, in the order of the format.
template <typename T>
std::strong_ordering compare(const T& a, const T& b) {
    return Order<T>::compare(a, b);
}

/// Checks if the values `a` and `b` are equal, as the format sees them.
///
/// # Note
/// - Every NaN is equal, and -0.0 equals 0.0, since each is one encoding.
template <typename T>
bool equal(const T& a, const T& b) {
    return Order<T>::equal(a, b);
}

/// Compares the values of the tuples `a` and `b` in turn, in the order of the format.
template <typename... T>
std::strong_ordering compare_each(const std::tuple<const T&...>& a,
                                  const std::tuple<const T&...>& b) {
    std::strong_ordering order = std::strong_ordering::equal;
    [&]<std::size_t... I>(std::index_sequence<I...>) {
        static_cast<void>(
            (((order = proto_packet::compare(std::get<I>(a), std::get<I>(b))) == 0) && ...));
    }(std::index_sequence_for<T...>{});
    return order;
}

/// The order of the format, as a comparator of the ordered containers.
struct Less {
    using is_transparent = void;

    /// Checks if the value `a` comes before the value `b`.
    template <typename T>
    bool operator()(const T& a, const T& b) const {
        return Order<T>::compare(a, b) < 0;
    }

    /// Checks if the text `a` comes before the text `b`.
    bool operator()(std::string_view a, std::string_view b) const noexcept {
        return a < b;
    }

    /// Checks if the integer `a` comes before the integer `b`.
    bool operator()(BigIntRef a, BigIntRef b) const noexcept {
        return a < b;
    }
};

/// A `set<T>`, in the order of the format.
template <typename T>
using Set = std::set<T, Less>;

/// A `map<K, V>`, in the order of the format.
template <typename K, typename V>
using Map = std::map<K, V, Less>;

/// The order of a float: by value, with every NaN last.
template <typename F>
struct FloatOrder {
    static std::strong_ordering compare(F a, F b) {
        if (std::isnan(a)) {
            return std::isnan(b) ? std::strong_ordering::equal : std::strong_ordering::greater;
        }
        if (std::isnan(b)) {
            return std::strong_ordering::less;
        }
        if (a < b) {
            return std::strong_ordering::less;
        }
        return b < a ? std::strong_ordering::greater : std::strong_ordering::equal;
    }

    static bool equal(F a, F b) {
        return std::isnan(a) ? std::isnan(b) : !std::isnan(b) && !(a < b) && !(b < a);
    }
};

template <>
struct Order<float> : FloatOrder<float> {};

template <>
struct Order<double> : FloatOrder<double> {};

/// The order of an entry of a map: by its key, then by its value.
template <typename K, typename V>
struct Order<std::pair<const K, V>> {
    static std::strong_ordering compare(const std::pair<const K, V>& a,
                                        const std::pair<const K, V>& b) {
        if (const std::strong_ordering order = Order<K>::compare(a.first, b.first); order != 0) {
            return order;
        }
        return Order<V>::compare(a.second, b.second);
    }

    static bool equal(const std::pair<const K, V>& a, const std::pair<const K, V>& b) {
        return Order<K>::equal(a.first, b.first) && Order<V>::equal(a.second, b.second);
    }
};

/// The order of a sequence: by its elements, with a prefix first.
template <typename S>
struct SequenceOrder {
    /// The order of an element.
    using Element = Order<typename S::value_type>;

    static std::strong_ordering compare(const S& a, const S& b) {
        auto x = a.begin();
        auto y = b.begin();
        for (; x != a.end() && y != b.end(); ++x, ++y) {
            if (const std::strong_ordering order = Element::compare(*x, *y); order != 0) {
                return order;
            }
        }
        if (x == a.end()) {
            return y == b.end() ? std::strong_ordering::equal : std::strong_ordering::less;
        }
        return std::strong_ordering::greater;
    }

    static bool equal(const S& a, const S& b) {
        if (a.size() != b.size()) {
            return false;
        }
        auto y = b.begin();
        for (auto x = a.begin(); x != a.end(); ++x, ++y) {
            if (!Element::equal(*x, *y)) {
                return false;
            }
        }
        return true;
    }
};

template <typename T>
struct Order<std::vector<T>> : SequenceOrder<std::vector<T>> {};

template <typename T, std::size_t N>
struct Order<std::array<T, N>> : SequenceOrder<std::array<T, N>> {};

template <typename T>
struct Order<std::set<T, Less>> : SequenceOrder<std::set<T, Less>> {};

template <typename K, typename V>
struct Order<std::map<K, V, Less>> : SequenceOrder<std::map<K, V, Less>> {};

/// The order of an optional value: an absent value first.
template <typename T>
struct Order<std::optional<T>> {
    static std::strong_ordering compare(const std::optional<T>& a, const std::optional<T>& b) {
        if (a && b) {
            return Order<T>::compare(*a, *b);
        }
        return a.has_value() <=> b.has_value();
    }

    static bool equal(const std::optional<T>& a, const std::optional<T>& b) {
        if (a && b) {
            return Order<T>::equal(*a, *b);
        }
        return a.has_value() == b.has_value();
    }
};

/// The order of a box: the order of its value.
template <typename T>
struct Order<Box<T>> {
    static std::strong_ordering compare(const Box<T>& a, const Box<T>& b) {
        return Order<T>::compare(*a, *b);
    }

    static bool equal(const Box<T>& a, const Box<T>& b) {
        return Order<T>::equal(*a, *b);
    }
};

/// Checks if the values of the boxes `a` and `b` are equal.
template <typename T>
bool operator==(const Box<T>& a, const Box<T>& b) {
    return Order<T>::equal(*a, *b);
}

/// Compares the values of the boxes `a` and `b`.
template <typename T>
std::strong_ordering operator<=>(const Box<T>& a, const Box<T>& b) {
    return Order<T>::compare(*a, *b);
}

} // namespace proto_packet
