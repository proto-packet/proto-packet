#pragma once

#include <algorithm>
#include <array>
#include <chrono>
#include <compare>
#include <cstdint>
#include <memory>
#include <span>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>

#include <proto_packet/int128.hpp>

namespace proto_packet {

/// A `date`, as days since 1970-01-01.
using Date = std::chrono::sys_days;

/// A `millitime`, as milliseconds since 1970-01-01 00:00:00 UTC.
using Millitime = std::chrono::sys_time<std::chrono::milliseconds>;

/// A `microtime`, as microseconds since 1970-01-01 00:00:00 UTC.
using Microtime = std::chrono::sys_time<std::chrono::microseconds>;

/// A `nanotime`, as nanoseconds since 1970-01-01 00:00:00 UTC.
using Nanotime = std::chrono::sys_time<std::chrono::nanoseconds>;

/// A `duration`, as nanoseconds.
using Duration = std::chrono::nanoseconds;

/// A `timeofday`, as nanoseconds since midnight.
///
/// # Note
/// - It must be less than a day to be encoded.
using TimeOfDay = std::chrono::nanoseconds;

/// A `bitset`, as its bits.
using Bitset = std::vector<bool>;

/// A `uuid`, as its 16 bytes in the order of RFC 9562.
struct Uuid {
    /// The bytes.
    std::array<std::uint8_t, 16> bytes = {};

    friend constexpr bool operator==(const Uuid& a, const Uuid& b) = default;
    friend constexpr std::strong_ordering operator<=>(const Uuid& a, const Uuid& b) = default;
};

/// A value on the heap, which a `box` field or case holds.
///
/// # Note
/// - A copy copies the value, so a box acts like the value itself.
/// - A box that was moved from has no value, and can only be assigned or destroyed.
/// - It is like `std::indirect`, which is C++26.
template <typename T>
class Box {
public:
    /// Creates a box of a value-initialized value.
    Box()
        : value_(std::make_unique<T>()) {}

    /// Creates a box of the `value`, which is copied or moved.
    ///
    /// # Note
    /// - Only a `T` is boxed, so the type `T` can be incomplete where a box is declared.
    template <typename U>
        requires std::is_same_v<std::remove_cvref_t<U>, T>
    Box(U&& value)
        : value_(std::make_unique<T>(std::forward<U>(value))) {}

    /// Creates a box of a copy of the value of the `other` box.
    Box(const Box& other)
        : value_(other.value_ ? std::make_unique<T>(*other.value_) : nullptr) {}

    /// Creates a box of the value of the `other` box, which then has no value.
    Box(Box&& other) noexcept = default;

    /// Sets the value to a copy of the value of the `other` box.
    Box& operator=(const Box& other) {
        if (this != &other) {
            value_ = other.value_ ? std::make_unique<T>(*other.value_) : nullptr;
        }
        return *this;
    }

    /// Sets the value to the value of the `other` box, which then has no value.
    Box& operator=(Box&& other) noexcept = default;

    ~Box() = default;

    /// Gets the value.
    T& operator*() noexcept {
        return *value_;
    }

    /// Gets the value.
    const T& operator*() const noexcept {
        return *value_;
    }

    /// Gets the value.
    T* operator->() noexcept {
        return value_.get();
    }

    /// Gets the value.
    const T* operator->() const noexcept {
        return value_.get();
    }

    /// Checks if the box has no value, since it was moved from.
    bool valueless_after_move() const noexcept {
        return !value_;
    }

private:
    std::unique_ptr<T> value_;
};

/// Gets an array of `N` copies of the `value`. (ex: the default of an array of enums)
template <std::size_t N, typename T>
constexpr std::array<T, N> filled(const T& value) {
    std::array<T, N> result;
    result.fill(value);
    return result;
}

/// The name and the tag number of a field of a struct or a message.
struct FieldInfo {
    /// The name in the schema.
    std::string_view name;

    /// The tag number, which is 0 for a field of a struct.
    std::uint16_t tag = 0;
};

/// A field of a message that its type doesn't know, which it keeps and writes back.
struct UnknownField {
    /// The tag number.
    std::uint16_t tag = 0;

    /// The encoded value.
    std::vector<std::uint8_t> value;

    friend bool operator==(const UnknownField& a, const UnknownField& b) = default;
    friend std::strong_ordering operator<=>(const UnknownField& a, const UnknownField& b) = default;
};

/// The fields of a message that its type doesn't know, in the order of their tag numbers.
class UnknownFields {
public:
    /// The iterator of the fields.
    using const_iterator = std::vector<UnknownField>::const_iterator;

    /// Gets the number of fields.
    std::size_t size() const noexcept {
        return fields_.size();
    }

    /// Checks if there are no fields.
    bool empty() const noexcept {
        return fields_.empty();
    }

    /// Gets the first field.
    const_iterator begin() const noexcept {
        return fields_.begin();
    }

    /// Gets the end of the fields.
    const_iterator end() const noexcept {
        return fields_.end();
    }

    /// Gets the field with the `tag`, or null if there is none.
    const UnknownField* find(std::uint16_t tag) const noexcept {
        const auto field = lower_bound(tag);
        return field != fields_.end() && field->tag == tag ? &*field : nullptr;
    }

    /// Adds the field with the `tag` and the encoded `value`.
    ///
    /// Returns `false` if the `tag` is 0 or there already is a field with it.
    ///
    /// # Note
    /// - A message with a field of the `tag` can't be encoded.
    bool insert(std::uint16_t tag, std::vector<std::uint8_t> value) {
        const auto field = lower_bound(tag);
        if (tag == 0 || (field != fields_.end() && field->tag == tag)) {
            return false;
        }
        fields_.insert(field, UnknownField{.tag = tag, .value = std::move(value)});
        return true;
    }

    /// Replaces the fields with `fields`, sorting by tag and rejecting tag 0 or duplicates.
    bool assign_unsorted(std::vector<UnknownField> fields) {
        std::ranges::sort(fields, {}, &UnknownField::tag);
        if (!fields.empty() && fields.front().tag == 0) {
            return false;
        }
        for (std::size_t i = 1; i < fields.size(); ++i) {
            if (fields[i - 1].tag == fields[i].tag) {
                return false;
            }
        }
        fields_ = std::move(fields);
        return true;
    }

    /// Removes the field with the `tag`. Returns `true` if there was one.
    bool erase(std::uint16_t tag) {
        const auto field = lower_bound(tag);
        if (field == fields_.end() || field->tag != tag) {
            return false;
        }
        fields_.erase(field);
        return true;
    }

    /// Removes every field.
    void clear() noexcept {
        fields_.clear();
    }

    friend bool operator==(const UnknownFields& a, const UnknownFields& b) = default;

    friend std::strong_ordering operator<=>(const UnknownFields& a, const UnknownFields& b) {
        return a.fields_ <=> b.fields_;
    }

private:
    /// Gets the first field with a tag that isn't less than the `tag`.
    std::vector<UnknownField>::const_iterator lower_bound(std::uint16_t tag) const noexcept {
        return std::ranges::lower_bound(fields_, tag, {}, &UnknownField::tag);
    }

    std::vector<UnknownField> fields_;
};

/// A case of a variant that its type doesn't know, which it keeps and writes back.
struct UnknownCase {
    /// The tag number.
    ///
    /// # Note
    /// - A variant with a tag of 0 or of a case it knows can't be encoded.
    std::uint16_t tag = 0;

    /// The encoded value.
    std::vector<std::uint8_t> value;

    friend bool operator==(const UnknownCase& a, const UnknownCase& b) = default;
    friend std::strong_ordering operator<=>(const UnknownCase& a, const UnknownCase& b) = default;
};

/// The names of the cases of the enum `T`, which the generated code specializes.
///
/// # Note
/// - `name(value)` gets the name of the case of the `value`, or no name if it is unknown.
/// - `from_name(name, value)` sets the `value` to the case with the `name`, if there is one.
template <typename T>
struct EnumCases;

} // namespace proto_packet
