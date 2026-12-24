#pragma once

#include <array>
#include <chrono>
#include <coroutine>
#include <cstddef>
#include <cstdint>
#include <functional>
#include <list>
#include <memory>
#include <mutex>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <thread>
#include <utility>
#include <vector>

#include <curl/curl.h>

#include <proto_packet/curl.hpp>
#include <proto_packet/detail/bytes.hpp>
#include <proto_packet/service/async_transport.hpp>
#include <proto_packet/service/client_error.hpp>
#include <proto_packet/service/client_result.hpp>
#include <proto_packet/service/format.hpp>
#include <proto_packet/service/task.hpp>

#if LIBCURL_VERSION_NUM < 0x074400
#error "the HTTP transport of coroutines needs libcurl 7.68 or later"
#endif

namespace proto_packet::detail {

/// A handle of libcurl that makes many calls at once, which it cleans up.
using CurlMultiHandle = std::unique_ptr<CURLM, decltype(&curl_multi_cleanup)>;

class CurlLoop;

/// A call on the thread of a loop, which the coroutine that makes it awaits.
///
/// # Note
/// - It keeps the loop until the call ends.
class CurlTransfer {
public:
    CurlTransfer(std::shared_ptr<CurlLoop> loop, CurlCall& call) noexcept
        : loop_(std::move(loop)), call_(call) {}

    // NOLINTNEXTLINE(readability-convert-member-functions-to-static)
    bool await_ready() const noexcept {
        return false;
    }

    /// Gives the call to the thread, where the `waiter` goes on once the call ends.
    void await_suspend(std::coroutine_handle<> waiter);

    /// Gets the code that libcurl made the call with.
    CURLcode await_resume() const noexcept {
        return code_;
    }

private:
    friend class CurlLoop;

    std::shared_ptr<CurlLoop> loop_;
    CurlCall& call_;
    CURLcode code_ = CURLE_OK;
    std::coroutine_handle<> waiter_;

    /// The place of the call in the list of the loop that has it.
    std::list<CurlTransfer*>::iterator place_;
};

/// A thread that makes the calls of a transport and its copies, with one handle.
///
/// # Note
/// - Each call keeps the loop, so none is left when the loop is destroyed.
/// - The coroutine of a call can destroy the loop when it goes on, which is on the loop's own thread.
class CurlLoop {
public:
    /// Starts the thread, once the `setup` sets options of the handle.
    ///
    /// A handle without wakeups isn't used, since the thread would see a new call too late.
    explicit CurlLoop(const std::function<void(CURLM*)>& setup)
        : multi_(curl_multi_init(), curl_multi_cleanup) {
        if (multi_ == nullptr || curl_multi_wakeup(multi_.get()) != CURLM_OK) {
            throw std::runtime_error("libcurl can't make a handle");
        }
        if (setup) {
            setup(multi_.get());
        }
        thread_ = std::thread([this] {
            run();
        });
    }

    CurlLoop(const CurlLoop&) = delete;
    CurlLoop(CurlLoop&&) = delete;
    CurlLoop& operator=(const CurlLoop&) = delete;
    CurlLoop& operator=(CurlLoop&&) = delete;

    /// Ends the thread, and waits for it unless it is this one.
    ~CurlLoop() {
        if (thread_.get_id() == std::this_thread::get_id()) {
            *is_destroyed_ = true;
            thread_.detach();
            return;
        }
        {
            const std::scoped_lock lock(mutex_);
            is_stopped_ = true;
        }
        curl_multi_wakeup(multi_.get());
        thread_.join();
    }

    /// Gives the `transfer` to the thread, which can end it before this returns.
    void add(CurlTransfer& transfer) {
        std::list<CurlTransfer*> added{&transfer};
        transfer.place_ = added.begin();
        {
            const std::scoped_lock lock(mutex_);
            waiting_.splice(waiting_.end(), added);
        }
        curl_multi_wakeup(multi_.get());
    }

private:
    /// The longest wait of the thread, which a wakeup ends.
    static constexpr int max_wait_ms = 60'000;

    /// Makes the calls until the loop is destroyed.
    void run() {
        bool is_destroyed = false;
        is_destroyed_ = &is_destroyed;
        while (start_waiting()) {
            int running = 0;
            const CURLMcode code = curl_multi_perform(multi_.get(), &running);
            end_made();
            if (code != CURLM_OK) {
                fail_all(code);
            }
            while (!ended_.empty()) {
                const std::coroutine_handle<> waiter = ended_.front()->waiter_;
                ended_.pop_front();
                waiter.resume();
                if (is_destroyed) {
                    return;
                }
            }
            wait();
        }
    }

    /// Starts the calls that wait for the thread. Returns false when the thread is to end.
    bool start_waiting() {
        std::list<CurlTransfer*> started;
        {
            const std::scoped_lock lock(mutex_);
            if (is_stopped_) {
                return false;
            }
            started.swap(waiting_);
        }
        while (!started.empty()) {
            CurlTransfer& transfer = *started.front();
            transfers_.splice(transfers_.end(), started, transfer.place_);
            CURL* const handle = transfer.call_.handle.get();
            curl_easy_setopt(handle, CURLOPT_PRIVATE, &transfer);
            const CURLMcode code = curl_multi_add_handle(multi_.get(), handle);
            if (code != CURLM_OK) {
                fail(transfer, code);
            }
        }
        return true;
    }

    /// Waits until libcurl has work, or until a wakeup.
    ///
    /// # Note
    /// - It fails when a call has a socket that the platform can't wait for. (ex: number 1,024 on macOS)
    /// - The calls don't need it to go on, so the thread sleeps for a moment instead.
    void wait() {
        if (curl_multi_poll(multi_.get(), nullptr, 0, max_wait_ms, nullptr) != CURLM_OK) {
            std::this_thread::sleep_for(std::chrono::milliseconds(1));
        }
    }

    /// Ends the calls that libcurl made.
    void end_made() {
        int left = 0;
        while (const CURLMsg* const message = curl_multi_info_read(multi_.get(), &left)) {
            if (message->msg == CURLMSG_DONE) {
                char* transfer = nullptr;
                curl_easy_getinfo(message->easy_handle, CURLINFO_PRIVATE, &transfer);
                end(*reinterpret_cast<CurlTransfer*>(transfer), message->data.result);
            }
        }
    }

    /// Ends every call with the error of the `code`, which is the one of the whole handle.
    void fail_all(CURLMcode code) {
        while (!transfers_.empty()) {
            fail(*transfers_.front(), code);
        }
    }

    /// Ends the `transfer` with the error of the `code`.
    void fail(CurlTransfer& transfer, CURLMcode code) {
        const std::string_view text = curl_multi_strerror(code);
        std::array<char, CURL_ERROR_SIZE>& message = transfer.call_.message;
        message[text.copy(message.data(), message.size() - 1)] = '\0';
        end(transfer, CURLE_FAILED_INIT);
    }

    /// Ends the `transfer` with the `code`, whose coroutine goes on after the other calls end too.
    void end(CurlTransfer& transfer, CURLcode code) {
        curl_multi_remove_handle(multi_.get(), transfer.call_.handle.get());
        transfer.code_ = code;
        ended_.splice(ended_.end(), transfers_, transfer.place_);
    }

    CurlMultiHandle multi_;
    std::mutex mutex_;

    /// The calls that wait for the thread, under the mutex.
    std::list<CurlTransfer*> waiting_;

    /// Whether the thread is to end, under the mutex.
    bool is_stopped_ = false;

    /// The calls that libcurl makes, which only the thread uses.
    std::list<CurlTransfer*> transfers_;

    /// The calls that ended and whose coroutines go on next, which only the thread uses.
    std::list<CurlTransfer*> ended_;

    /// Tells the thread that the loop was destroyed on it, which only the thread uses.
    bool* is_destroyed_ = nullptr;

    std::thread thread_;
};

inline void CurlTransfer::await_suspend(std::coroutine_handle<> waiter) {
    waiter_ = waiter;

    // the call can end and destroy this transfer before `add` returns, so the loop is kept here
    const std::shared_ptr<CurlLoop> loop = loop_;
    loop->add(*this);
}

} // namespace proto_packet::detail

namespace proto_packet {

/// An [AsyncTransport] that calls a service over HTTP with libcurl, like an [HttpTransport].
///
/// # Note
/// - A transport and its copies make all their calls on one thread, which ends with the last of them.
/// - What awaits a call goes on on that thread, so work that blocks there holds up the other calls.
/// - Calls at once share a connection with HTTP/2, and have one each with HTTP/1.1.
/// - The program calls `curl_global_init` before it makes a transport, as libcurl needs.
/// - A program waits for its tasks before it exits.
class AsyncHttpTransport final : public AsyncTransport {
public:
    /// Creates a new `AsyncHttpTransport` of the services at the `url`. (ex: `https://example.com/api`)
    ///
    /// The `setup` sets options of the handle that makes all the calls. (ex: the most connections)
    ///
    /// # Note
    /// - It throws an exception when libcurl can't make the handle, or when the thread can't start.
    explicit AsyncHttpTransport(std::string url, const std::function<void(CURLM*)>& setup = {})
        : AsyncHttpTransport(HttpTransport(std::move(url)),
                             std::make_shared<detail::CurlLoop>(setup)) {}

    /// Gets a copy that sends the header with the `name` and the `value` with every call. (ex: `Authorization`)
    AsyncHttpTransport with_header(std::string_view name, std::string_view value) const {
        return {http_.with_header(name, value), loop_};
    }

    /// Gets a copy in the `format`, which is binary by default.
    AsyncHttpTransport with_format(Format format) const {
        return {http_.with_format(format), loop_};
    }

    /// Gets a copy with a maximum response size of `max_bytes`, or the default when 0.
    AsyncHttpTransport with_max_response_bytes(std::size_t max_bytes) const {
        return {http_.with_max_response_bytes(max_bytes), loop_};
    }

    /// Gets a copy whose `setup` sets more options of the handle of each call. (ex: a timeout)
    ///
    /// # Note
    /// - The `setup` runs after the options of the call are set, and can run on many threads at once.
    /// - The transport uses the `CURLOPT_PRIVATE` of the handle.
    AsyncHttpTransport with_setup(std::function<void(CURL*)> setup) const {
        return {http_.with_setup(std::move(setup)), loop_};
    }

    Format format() const noexcept override {
        return http_.format();
    }

    Task<ClientResult<std::vector<std::uint8_t>>> call(std::string_view service,
                                                       std::string_view call,
                                                       Bytes request) const override {
        detail::CurlCall made;
        if (std::optional<ClientError> error = http_.prepare(made, service, call, request)) {
            co_return std::move(*error);
        }
        const std::shared_ptr<detail::CurlPool> pool = http_.pool_;
        // the await changes the transfer, which the lint doesn't see
        // NOLINTNEXTLINE(misc-const-correctness)
        detail::CurlTransfer transfer(loop_, made);
        const CURLcode code = co_await transfer;
        co_return detail::curl_end(made, *pool, code);
    }

private:
    AsyncHttpTransport(HttpTransport http, std::shared_ptr<detail::CurlLoop> loop)
        : http_(std::move(http)), loop_(std::move(loop)) {}

    HttpTransport http_;
    std::shared_ptr<detail::CurlLoop> loop_;
};

} // namespace proto_packet
