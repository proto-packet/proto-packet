#pragma once

#include <cstdint>
#include <string_view>
#include <utility>
#include <variant>
#include <vector>

#include <proto_packet/detail/bytes.hpp>
#include <proto_packet/service/async_service.hpp>
#include <proto_packet/service/client_result.hpp>
#include <proto_packet/service/format.hpp>
#include <proto_packet/service/service_error.hpp>
#include <proto_packet/service/service_result.hpp>
#include <proto_packet/service/task.hpp>

namespace proto_packet {

/// A transport whose calls are coroutines, which is a [Transport] that doesn't block.
///
/// # Note
/// - A client generated with `--coroutines` makes its calls through one.
class AsyncTransport {
public:
    virtual ~AsyncTransport() = default;

    /// Gets the format of the requests and the responses, which is binary unless the transport
    /// says.
    virtual Format format() const noexcept {
        return Format::Binary;
    }

    /// Calls the `call` of the `service` with the `request`. (ex: `services.Greeter` and `greet`)
    ///
    /// Gets the response.
    ///
    /// # Note
    /// - The `service`, the `call` and the bytes of the `request` outlive the task.
    ///
    /// # Errors
    /// - `Transport`: the call didn't reach the service, or its response didn't come back.
    /// - `Service`: the service answered with an error.
    virtual Task<ClientResult<std::vector<std::uint8_t>>> call(std::string_view service,
                                                               std::string_view call,
                                                               Bytes request) const = 0;
};

/// An [AsyncTransport] that calls a service in this process, with the same context for every call.
///
/// # Note
/// - A call of another service is `NotFound`.
/// - An exception of a call goes through.
template <typename Context = std::monostate>
class AsyncLocalTransport final : public AsyncTransport {
public:
    /// Creates a new `AsyncLocalTransport` of the `service`, which outlives it, with the `context` of its calls.
    ///
    /// The `format` of the requests and the responses is binary by default.
    AsyncLocalTransport(const AsyncService<Context>& service, Context context,
                        Format format = Format::Binary)
        : service_(service), context_(std::move(context)), format_(format) {}

    Format format() const noexcept override {
        return format_;
    }

    Task<ClientResult<std::vector<std::uint8_t>>> call(std::string_view service,
                                                       std::string_view call,
                                                       Bytes request) const override {
        if (service != service_.name()) {
            co_return ServiceErrorReason::NotFound;
        }
        ServiceResult<std::vector<std::uint8_t>> response =
            co_await service_.handle(context_, call, format_, request);
        if (!response) {
            co_return response.error();
        }
        co_return std::move(*response);
    }

private:
    const AsyncService<Context>& service_;
    Context context_;
    Format format_;
};

} // namespace proto_packet
