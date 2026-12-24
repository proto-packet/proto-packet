#pragma once

#include <coroutine>
#include <cstdint>
#include <string_view>
#include <thread>
#include <type_traits>
#include <vector>

#include <proto_packet/detail/bytes.hpp>
#include <proto_packet/service/async_transport.hpp>
#include <proto_packet/service/client_result.hpp>
#include <proto_packet/service/format.hpp>
#include <proto_packet/service/task.hpp>
#include <proto_packet/service/transport.hpp>

namespace proto_packet::detail {

// NOLINTBEGIN(readability-convert-member-functions-to-static)

/// Goes on with the coroutine that awaits it on a new thread.
struct NewThread {
    bool await_ready() const noexcept {
        return false;
    }

    void await_suspend(std::coroutine_handle<> waiter) const {
        std::thread(waiter).detach();
    }

    void await_resume() const noexcept {}
};

// NOLINTEND(readability-convert-member-functions-to-static)

} // namespace proto_packet::detail

namespace proto_packet {

/// Runs the `work` that blocks on a thread of its own, and gets its value.
///
/// # Note
/// - What awaits it goes on on that thread.
/// - An exception of the `work` goes through, and so does the one of a thread that can't start.
/// - A program waits for its tasks before it exits.
template <typename F>
Task<std::invoke_result_t<F&>> on_thread(F work) {
    co_await detail::NewThread{};
    co_return work();
}

/// An [AsyncTransport] of a [Transport] that blocks, with a thread for each call.
class ThreadTransport final : public AsyncTransport {
public:
    /// Creates a new `ThreadTransport` of the `transport`, which outlives it and can call on many threads
    /// at once.
    explicit ThreadTransport(const Transport& transport) noexcept
        : transport_(transport) {}

    Format format() const noexcept override {
        return transport_.format();
    }

    Task<ClientResult<std::vector<std::uint8_t>>> call(std::string_view service,
                                                       std::string_view call,
                                                       Bytes request) const override {
        return on_thread([this, service, call, request] {
            return transport_.call(service, call, request);
        });
    }

private:
    const Transport& transport_;
};

} // namespace proto_packet
