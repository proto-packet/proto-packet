#pragma once

#include <cstdint>
#include <optional>
#include <string>
#include <utility>

#include <proto_packet/error.hpp>
#include <proto_packet/service/service_error.hpp>

namespace proto_packet {

/// The kind of a client error.
enum class ClientErrorKind : std::uint8_t {
    /// The request can't be encoded.
    InvalidRequest,

    /// The call didn't reach the service, or its response didn't come back.
    Transport,

    /// The service answered with an error.
    Service,

    /// The response can't be decoded.
    InvalidResponse,
};

/// An error of a call of a client.
class ClientError {
public:
    /// Creates the `Service` error of the `error` the service answered with.
    ClientError(ServiceError error) noexcept
        : kind_(ClientErrorKind::Service), service_error_(std::move(error)) {}

    /// Creates the `Service` error of the `reason`.
    ClientError(ServiceErrorReason reason) noexcept
        : ClientError(ServiceError(reason)) {}

    /// Creates the `InvalidRequest` error of the `error` that kept the request from being encoded.
    static ClientError invalid_request(Error error) noexcept {
        return {ClientErrorKind::InvalidRequest, error, {}};
    }

    /// Creates the `Transport` error with the `message` that says why. (ex: `connection refused`)
    static ClientError transport(std::string message) noexcept {
        return {ClientErrorKind::Transport, Error::None, std::move(message)};
    }

    /// Creates the `InvalidResponse` error of the `error` that kept the response from being decoded.
    static ClientError invalid_response(Error error) noexcept {
        return {ClientErrorKind::InvalidResponse, error, {}};
    }

    /// Gets the kind.
    ClientErrorKind kind() const noexcept {
        return kind_;
    }

    /// Gets the error of the codec of an `InvalidRequest` or an `InvalidResponse` error.
    ///
    /// # Note
    /// - It is [Error::None] for another kind.
    Error error() const noexcept {
        return error_;
    }

    /// Gets the message of a `Transport` error, which is empty for another kind.
    const std::string& message() const noexcept {
        return message_;
    }

    /// Gets the error the service answered with, if it answered with one.
    const std::optional<ServiceError>& service_error() const noexcept {
        return service_error_;
    }

    /// Checks if `a` and `b` are equal: their kinds and what they hold.
    friend bool operator==(const ClientError& a, const ClientError& b) = default;

private:
    /// Creates the error of the `kind`, with the `error` of a codec and the `message` of a
    /// transport.
    ClientError(ClientErrorKind kind, Error error, std::string message) noexcept
        : kind_(kind), error_(error), message_(std::move(message)) {}

    ClientErrorKind kind_;
    Error error_ = Error::None;
    std::string message_;
    std::optional<ServiceError> service_error_;
};

/// Gets the text of the `error`. (ex: `invalid response: too short`)
///
/// # Note
/// - A `Service` error is the text of the error of the service. (ex: `404 Not Found`)
inline std::string to_string(const ClientError& error) {
    switch (error.kind()) {
        case ClientErrorKind::InvalidRequest:
            return "invalid request: " + std::string(message(error.error()));
        case ClientErrorKind::Transport:
            return "transport error: " + error.message();
        case ClientErrorKind::Service:
            break;
        case ClientErrorKind::InvalidResponse:
            return "invalid response: " + std::string(message(error.error()));
    }
    const std::optional<ServiceError>& service_error = error.service_error();
    return service_error ? to_string(*service_error) : std::string();
}

} // namespace proto_packet
