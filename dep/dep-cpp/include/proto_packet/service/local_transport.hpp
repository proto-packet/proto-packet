#pragma once

#include <cstdint>
#include <string_view>
#include <utility>
#include <variant>
#include <vector>

#include <proto_packet/detail/bytes.hpp>
#include <proto_packet/service/client_result.hpp>
#include <proto_packet/service/format.hpp>
#include <proto_packet/service/service.hpp>
#include <proto_packet/service/service_error.hpp>
#include <proto_packet/service/service_result.hpp>
#include <proto_packet/service/transport.hpp>

namespace proto_packet {

/// A transport that calls a service in this process, with the same context for every call.
///
/// # Note
/// - A call of another service is `NotFound`.
/// - An exception of a call goes through.
template <typename Context = std::monostate>
class LocalTransport final : public Transport {
public:
    /// Creates a new `LocalTransport` of the `service`, which outlives it, with the `context` of its calls.
    ///
    /// The `format` of the requests and the responses is binary by default.
    LocalTransport(const Service<Context>& service, Context context,
                   Format format = Format::Binary)
        : service_(service), context_(std::move(context)), format_(format) {}

    Format format() const noexcept override {
        return format_;
    }

    ClientResult<std::vector<std::uint8_t>> call(std::string_view service, std::string_view call,
                                                 Bytes request) const override {
        if (service != service_.name()) {
            return ServiceErrorReason::NotFound;
        }
        ServiceResult<std::vector<std::uint8_t>> response =
            service_.handle(context_, call, format_, request);
        if (!response) {
            return response.error();
        }
        return std::move(*response);
    }

private:
    const Service<Context>& service_;
    Context context_;
    Format format_;
};

} // namespace proto_packet
