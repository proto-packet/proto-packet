#pragma once

#include <cstdlib>
#include <utility>

#include <proto_packet/error.hpp>

namespace proto_packet {

/// A value, or the error that kept it from being made.
///
/// # Note
/// - It is like `std::expected<T, Error>`, which is C++23.
/// - It holds a value even when it has an error, so `T` is default-constructible.
template <typename T>
class [[nodiscard]] Result {
public:
    /// Creates the result of the `value`.
    Result(T value)
        : value_(std::move(value)) {}

    /// Creates the result of the `error`, which isn't [Error::None].
    Result(Error error)
        : error_(error) {}

    /// Creates the result of a value made in place from the `args`.
    template <typename... Args>
    explicit Result(std::in_place_t, Args&&... args)
        : value_(std::forward<Args>(args)...) {}

    /// Sets the result to the `error`, unless it is [Error::None].
    void fail(Error error) noexcept {
        if (error != Error::None) {
            error_ = error;
        }
    }

    /// Checks if there is a value.
    bool has_value() const noexcept {
        return error_ == Error::None;
    }

    /// Checks if there is a value.
    explicit operator bool() const noexcept {
        return has_value();
    }

    /// Gets the value.
    ///
    /// # Note
    /// - The program aborts if there is an error.
    T& value() & {
        check();
        return value_;
    }

    /// Gets the value.
    ///
    /// # Note
    /// - The program aborts if there is an error.
    const T& value() const& {
        check();
        return value_;
    }

    /// Gets the value.
    ///
    /// # Note
    /// - The program aborts if there is an error.
    T&& value() && {
        check();
        return std::move(value_);
    }

    /// Gets the value, which must be there.
    T& operator*() & noexcept {
        return value_;
    }

    /// Gets the value, which must be there.
    const T& operator*() const& noexcept {
        return value_;
    }

    /// Gets the value, which must be there.
    T&& operator*() && noexcept {
        return std::move(value_);
    }

    /// Gets the value, which must be there.
    T* operator->() noexcept {
        return &value_;
    }

    /// Gets the value, which must be there.
    const T* operator->() const noexcept {
        return &value_;
    }

    /// Gets the error, or [Error::None] if there is a value.
    Error error() const noexcept {
        return error_;
    }

private:
    /// Aborts if there is no value.
    void check() const noexcept {
        if (!has_value()) {
            std::abort();
        }
    }

    T value_{};
    Error error_ = Error::None;
};

} // namespace proto_packet
