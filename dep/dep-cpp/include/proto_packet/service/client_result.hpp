#pragma once

#include <cstdlib>
#include <optional>
#include <utility>

#include <proto_packet/service/client_error.hpp>
#include <proto_packet/service/service_error.hpp>

namespace proto_packet {

/// A value, or the client error that kept it from being made.
///
/// # Note
/// - It is like `std::expected<T, ClientError>`, which is C++23.
/// - It holds a value even when it has an error, so `T` is default-constructible.
template <typename T>
class [[nodiscard]] ClientResult {
public:
    /// Creates the result of the `value`.
    ClientResult(T value)
        : value_(std::move(value)) {}

    /// Creates the result of the `error`.
    ClientResult(ClientError error)
        : error_(std::move(error)) {}

    /// Creates the result of the `Service` error of the `error` the service answered with.
    ClientResult(ServiceError error)
        : error_(std::move(error)) {}

    /// Creates the result of the `Service` error of the `reason`.
    ClientResult(ServiceErrorReason reason)
        : error_(reason) {}

    /// Creates the result of a value made in place from the `args`.
    template <typename... Args>
    explicit ClientResult(std::in_place_t, Args&&... args)
        : value_(std::forward<Args>(args)...) {}

    /// Checks if there is a value.
    bool has_value() const noexcept {
        return !error_.has_value();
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

    /// Gets the error.
    ///
    /// # Note
    /// - The program aborts if there is a value.
    const ClientError& error() const noexcept {
        if (!error_) {
            std::abort();
        }
        return *error_;
    }

private:
    /// Aborts if there is no value.
    void check() const noexcept {
        if (!has_value()) {
            std::abort();
        }
    }

    T value_{};
    std::optional<ClientError> error_;
};

} // namespace proto_packet
