#pragma once

#include <cstdint>
#include <span>
#include <string_view>
#include <variant>
#include <vector>

#include <proto_packet/detail/bytes.hpp>
#include <proto_packet/service/format.hpp>
#include <proto_packet/service/service.hpp>
#include <proto_packet/service/service_result.hpp>
#include <proto_packet/service/task.hpp>

namespace proto_packet {

/// A service whose calls are coroutines, which is a [Service] that doesn't block.
///
/// # Note
/// - The code generated with `--coroutines` implements this with a dispatcher of the interface of a
///   service.
template <typename Context = std::monostate>
class AsyncService {
public:
    virtual ~AsyncService() = default;

    /// Gets the name of the service. (ex: `services.Greeter`)
    virtual std::string_view name() const noexcept = 0;

    /// Gets the names of the calls. (ex: `greet`)
    virtual std::span<const std::string_view> calls() const noexcept = 0;

    /// Handles the `call` with its `context` and its `request` in the `format`.
    ///
    /// Gets the response in the same format.
    ///
    /// # Note
    /// - The `context`, the `call` and the bytes of the `request` outlive the task.
    ///
    /// # Errors
    /// - `NotFound`: the service doesn't have the call.
    /// - `BadRequest`: the `request` isn't a value of its type.
    /// - The error of the call.
    virtual Task<ServiceResult<std::vector<std::uint8_t>>> handle(const Context& context,
                                                                  std::string_view call,
                                                                  Format format,
                                                                  Bytes request) const = 0;
};

/// A [Service] that waits for each call of an [AsyncService], for a server with a thread for each call.
template <typename Context = std::monostate>
class BlockingService final : public Service<Context> {
public:
    /// Creates a new `BlockingService` of the `service`, which outlives it.
    explicit BlockingService(const AsyncService<Context>& service) noexcept
        : service_(service) {}

    std::string_view name() const noexcept override {
        return service_.name();
    }

    std::span<const std::string_view> calls() const noexcept override {
        return service_.calls();
    }

    ServiceResult<std::vector<std::uint8_t>> handle(const Context& context, std::string_view call,
                                                    Format format, Bytes request) const override {
        return sync_wait(service_.handle(context, call, format, request));
    }

private:
    const AsyncService<Context>& service_;
};

} // namespace proto_packet
