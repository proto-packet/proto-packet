#pragma once

#include <cstdint>
#include <initializer_list>
#include <optional>
#include <string>
#include <string_view>
#include <utility>

namespace proto_packet {

/// The reason for a service error, which is an HTTP status and has its status code.
enum class ServiceErrorReason : std::uint16_t {
    /// 400 Bad Request.
    BadRequest = 400,

    /// 401 Unauthorized.
    Unauthorized = 401,

    /// 403 Forbidden.
    Forbidden = 403,

    /// 404 Not Found.
    NotFound = 404,

    /// 405 Method Not Allowed.
    MethodNotAllowed = 405,

    /// 408 Request Timeout.
    RequestTimeout = 408,

    /// 409 Conflict.
    Conflict = 409,

    /// 415 Unsupported Media Type.
    UnsupportedMediaType = 415,

    /// 429 Too Many Requests.
    TooManyRequests = 429,

    /// 500 Internal Server Error.
    InternalServerError = 500,

    /// 501 Not Implemented.
    NotImplemented = 501,

    /// 502 Bad Gateway.
    BadGateway = 502,

    /// 503 Service Unavailable.
    ServiceUnavailable = 503,

    /// 504 Gateway Timeout.
    GatewayTimeout = 504,
};

/// Gets the HTTP status code of the `reason`.
constexpr std::uint16_t status_code(ServiceErrorReason reason) noexcept {
    return static_cast<std::uint16_t>(reason);
}

/// Gets the HTTP reason phrase of the `reason`. (ex: `Not Found`)
constexpr std::string_view reason_phrase(ServiceErrorReason reason) noexcept {
    switch (reason) {
        case ServiceErrorReason::BadRequest:
            return "Bad Request";
        case ServiceErrorReason::Unauthorized:
            return "Unauthorized";
        case ServiceErrorReason::Forbidden:
            return "Forbidden";
        case ServiceErrorReason::NotFound:
            return "Not Found";
        case ServiceErrorReason::MethodNotAllowed:
            return "Method Not Allowed";
        case ServiceErrorReason::RequestTimeout:
            return "Request Timeout";
        case ServiceErrorReason::Conflict:
            return "Conflict";
        case ServiceErrorReason::UnsupportedMediaType:
            return "Unsupported Media Type";
        case ServiceErrorReason::TooManyRequests:
            return "Too Many Requests";
        case ServiceErrorReason::InternalServerError:
            return "Internal Server Error";
        case ServiceErrorReason::NotImplemented:
            return "Not Implemented";
        case ServiceErrorReason::BadGateway:
            return "Bad Gateway";
        case ServiceErrorReason::ServiceUnavailable:
            return "Service Unavailable";
        case ServiceErrorReason::GatewayTimeout:
            return "Gateway Timeout";
    }
    return {};
}

/// Gets the reason with the HTTP `status_code`.
constexpr std::optional<ServiceErrorReason> reason_from_status_code(std::uint16_t status_code) noexcept {
    for (const ServiceErrorReason reason :
         {ServiceErrorReason::BadRequest, ServiceErrorReason::Unauthorized,
          ServiceErrorReason::Forbidden, ServiceErrorReason::NotFound,
          ServiceErrorReason::MethodNotAllowed, ServiceErrorReason::RequestTimeout,
          ServiceErrorReason::Conflict, ServiceErrorReason::UnsupportedMediaType,
          ServiceErrorReason::TooManyRequests, ServiceErrorReason::InternalServerError,
          ServiceErrorReason::NotImplemented, ServiceErrorReason::BadGateway,
          ServiceErrorReason::ServiceUnavailable, ServiceErrorReason::GatewayTimeout}) {
        if (proto_packet::status_code(reason) == status_code) {
            return reason;
        }
    }
    return std::nullopt;
}

/// Gets the text of the `reason`, which is its status. (ex: `404 Not Found`)
inline std::string to_string(ServiceErrorReason reason) {
    return std::to_string(status_code(reason)) + " " + std::string(reason_phrase(reason));
}

/// An error of a call of a service.
class ServiceError {
public:
    /// Creates the error of the `reason`.
    ServiceError(ServiceErrorReason reason) noexcept
        : reason_(reason) {}

    /// Creates the error of the `reason`, with the `message` that says more. (ex: why it is bad)
    ServiceError(ServiceErrorReason reason, std::string message)
        : reason_(reason), message_(std::move(message)) {}

    /// Gets the reason.
    ServiceErrorReason reason() const noexcept {
        return reason_;
    }

    /// Gets the message.
    const std::optional<std::string>& message() const noexcept {
        return message_;
    }

    /// Checks if `a` and `b` are equal: their reasons and their messages.
    friend bool operator==(const ServiceError& a, const ServiceError& b) = default;

private:
    ServiceErrorReason reason_;
    std::optional<std::string> message_;
};

/// Gets the text of the `error`: its status, and its message. (ex: `400 Bad Request: too short`)
inline std::string to_string(const ServiceError& error) {
    std::string text = to_string(error.reason());
    const std::optional<std::string>& message = error.message();
    if (message) {
        text += ": ";
        text += *message;
    }
    return text;
}

} // namespace proto_packet
