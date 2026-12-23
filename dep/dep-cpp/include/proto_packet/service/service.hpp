#pragma once

#include <cstdint>
#include <span>
#include <string_view>
#include <variant>
#include <vector>

#include <proto_packet/detail/bytes.hpp>
#include <proto_packet/service/format.hpp>
#include <proto_packet/service/service_result.hpp>

namespace proto_packet {

/// A service that a transport can serve, which handles a call with its context and its encoded
/// request.
///
/// # Note
/// - The generated code implements this with a dispatcher of the interface of a service.
/// - The dispatcher of a `Greeter` is a `GreeterService`.
/// - The `Context` of a call is from the transport, and a service without one has `std::monostate`.
/// - The request and the response are encoded like any other value, with no length.
/// - They can also be in another format.
template <typename Context = std::monostate>
class Service {
public:
    virtual ~Service() = default;

    /// Gets the name of the service, which is its mod path and its type name. (ex:
    /// `services.Greeter`)
    virtual std::string_view name() const noexcept = 0;

    /// Gets the names of the calls.
    virtual std::span<const std::string_view> calls() const noexcept = 0;

    /// Handles the `call` with its `context` and the `request` in the `format`.
    ///
    /// Gets the response in that format.
    ///
    /// # Errors
    /// - `NotFound`: there is no such call.
    /// - `BadRequest`: the `request` isn't a value of the type of the call's request.
    /// - The error of the call.
    ///
    /// # Note
    /// - An exception of the call goes through.
    virtual ServiceResult<std::vector<std::uint8_t>> handle(const Context& context,
                                                            std::string_view call, Format format,
                                                            Bytes request) const = 0;
};

} // namespace proto_packet
