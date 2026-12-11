#pragma once

#include <cstdint>
#include <string_view>
#include <vector>

#include <proto_packet/detail/bytes.hpp>
#include <proto_packet/service/client_result.hpp>

namespace proto_packet {

/// A transport of the calls of a client, which sends a call to its service & gets its response.
///
/// # Note
/// - The generated client of a `Greeter` is a `GreeterClient`, which makes its calls through one.
/// - The request & the response are binary.
class Transport {
public:
    virtual ~Transport() = default;

    /// Calls the `call` of the `service` with the `request`. (ex: `services.Greeter` & `greet`)
    ///
    /// Gets the response.
    ///
    /// # Errors
    /// - `Transport`: the call didn't reach the service, or its response didn't come back.
    /// - `Service`: the service answered with an error.
    virtual ClientResult<std::vector<std::uint8_t>> call(std::string_view service,
                                                         std::string_view call,
                                                         Bytes request) const = 0;
};

} // namespace proto_packet
