#pragma once

#include <array>
#include <cstddef>
#include <cstdint>
#include <functional>
#include <memory>
#include <mutex>
#include <new>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include <curl/curl.h>

#include <proto_packet/detail/bytes.hpp>
#include <proto_packet/service/client_error.hpp>
#include <proto_packet/service/client_result.hpp>
#include <proto_packet/service/format.hpp>
#include <proto_packet/service/service_error.hpp>
#include <proto_packet/service/transport.hpp>

namespace proto_packet::detail {

/// A handle of libcurl, which it cleans up.
using CurlHandle = std::unique_ptr<CURL, decltype(&curl_easy_cleanup)>;

/// A list of headers of libcurl, which it frees.
using CurlHeaders = std::unique_ptr<curl_slist, decltype(&curl_slist_free_all)>;

/// The idle handles of a transport & its copies, which keep their connections for the next calls.
///
/// # Note
/// - A call takes a handle, so the calls on other threads have handles of their own.
class CurlPool {
public:
    CurlPool() = default;
    CurlPool(const CurlPool&) = delete;
    CurlPool(CurlPool&&) = delete;
    CurlPool& operator=(const CurlPool&) = delete;
    CurlPool& operator=(CurlPool&&) = delete;
    ~CurlPool() = default;

    /// Takes an idle handle, or makes one. Gets null when libcurl can't make one.
    CurlHandle take() {
        const std::scoped_lock lock(mutex_);
        if (idle_.empty()) {
            return {curl_easy_init(), curl_easy_cleanup};
        }
        CurlHandle handle = std::move(idle_.back());
        idle_.pop_back();
        return handle;
    }

    /// Gives back the `handle` of a call, without the options of the call.
    void give(CurlHandle handle) {
        curl_easy_reset(handle.get());
        const std::scoped_lock lock(mutex_);
        idle_.push_back(std::move(handle));
    }

private:
    std::mutex mutex_;
    std::vector<CurlHandle> idle_;
};

/// The body of a response, which grows as libcurl reads it.
struct CurlBody {
    std::vector<std::uint8_t> data;
    bool out_of_memory = false;
};

/// Appends the `count` bytes of the `data` to the [CurlBody] that is the `state`.
inline std::size_t curl_write(char* data, std::size_t size, std::size_t count, void* state) {
    auto* body = static_cast<CurlBody*>(state);
    const std::size_t len = size * count;
    try {
        body->data.insert(body->data.end(), data, data + len);
    } catch (...) {
        body->out_of_memory = true;
        return 0;
    }
    return len;
}

/// Gets the error of a response with the `status` & the `body`, which isn't a success.
///
/// A status that is a reason is a service error, & its message follows the reason phrase & `: `.
inline ClientError curl_status_error(long status, const std::vector<std::uint8_t>& body) {
    const std::optional<ServiceErrorReason> reason =
        status > 0 && status <= UINT16_MAX
            ? reason_from_status_code(static_cast<std::uint16_t>(status))
            : std::nullopt;
    if (!reason) {
        return ClientError::transport("unexpected status: " + std::to_string(status));
    }
    const std::string_view text(reinterpret_cast<const char*>(body.data()), body.size());
    const std::string_view phrase = reason_phrase(*reason);
    if (text.size() > phrase.size() + 2 && text.starts_with(phrase) &&
        text.substr(phrase.size(), 2) == ": ") {
        return ServiceError(*reason, std::string(text.substr(phrase.size() + 2)));
    }
    return *reason;
}

} // namespace proto_packet::detail

namespace proto_packet {

/// A transport that calls a service over HTTP with libcurl, like `handle_http` answers it.
///
/// # Note
/// - Each call is a `POST` of its request to `{url}/{name}/{call}`, with the media type of its format.
/// - An error is the reason of its status, with the body after its reason phrase as its message.
/// - A status that isn't a reason, & a call libcurl can't make, are `Transport` errors.
/// - A transport & its copies keep their connections for the next calls, & can call on many threads.
/// - The program calls `curl_global_init` before the first call, as libcurl needs.
class HttpTransport final : public Transport {
public:
    /// Creates a new `HttpTransport` of the services at the `url`. (ex: `https://example.com/api`)
    explicit HttpTransport(std::string url)
        : url_(std::move(url)), pool_(std::make_shared<detail::CurlPool>()) {
        while (url_.ends_with('/')) {
            url_.pop_back();
        }
    }

    /// Gets a copy that sends the header with the `name` & the `value` with every call. (ex: `Authorization`)
    HttpTransport with_header(std::string_view name, std::string_view value) const {
        HttpTransport copy = *this;
        copy.headers_.push_back(std::string(name) + ": " + std::string(value));
        return copy;
    }

    /// Gets a copy in the `format`, which is binary by default.
    HttpTransport with_format(Format format) const {
        HttpTransport copy = *this;
        copy.format_ = format;
        return copy;
    }

    /// Gets a copy whose `setup` sets more options of the handle of each call. (ex: a timeout)
    ///
    /// # Note
    /// - The `setup` runs after the options of the call are set, & can run on many threads at once.
    HttpTransport with_setup(std::function<void(CURL*)> setup) const {
        HttpTransport copy = *this;
        copy.setup_ = std::move(setup);
        return copy;
    }

    Format format() const noexcept override {
        return format_;
    }

    ClientResult<std::vector<std::uint8_t>> call(std::string_view service, std::string_view call,
                                                 Bytes request) const override {
        detail::CurlHandle handle = pool_->take();
        const detail::CurlHeaders headers = header_list();
        if (handle == nullptr || headers == nullptr) {
            return ClientError::transport("libcurl can't make a handle");
        }
        const std::string url = url_ + "/" + std::string(service) + "/" + std::string(call);
        detail::CurlBody body;
        std::array<char, CURL_ERROR_SIZE> message{};
        CURLcode code = set_options(handle.get(), url, headers.get(), request, body, message);
        if (code == CURLE_OK) {
            code = curl_easy_perform(handle.get());
        }
        long status = 0;
        if (code == CURLE_OK) {
            code = curl_easy_getinfo(handle.get(), CURLINFO_RESPONSE_CODE, &status);
        }
        pool_->give(std::move(handle));
        if (body.out_of_memory) {
            throw std::bad_alloc();
        }
        if (code != CURLE_OK) {
            return ClientError::transport(message[0] != '\0' ? std::string(message.data())
                                                             : std::string(curl_easy_strerror(code)));
        }
        if (status != 200) {
            return detail::curl_status_error(status, body.data);
        }
        return std::move(body.data);
    }

private:
    /// Gets the list of the headers of a call, which is null when libcurl can't make it.
    ///
    /// Without the `Expect` header, libcurl sends a large request without waiting for the server.
    detail::CurlHeaders header_list() const {
        const std::string content_type = "Content-Type: " + std::string(media_type(format_));
        detail::CurlHeaders list(curl_slist_append(nullptr, content_type.c_str()),
                                 curl_slist_free_all);
        for (const std::string& header : headers_) {
            append(list, header.c_str());
        }
        append(list, "Expect:");
        return list;
    }

    /// Appends the `line` to the `list`, which is null after it when libcurl can't append it.
    static void append(detail::CurlHeaders& list, const char* line) {
        if (list == nullptr) {
            return;
        }
        curl_slist* const old = list.release();
        curl_slist* const appended = curl_slist_append(old, line);
        if (appended == nullptr) {
            curl_slist_free_all(old);
        }
        list.reset(appended);
    }

    /// Sets the options of the `handle` of a call to the `url`, which reads into the `body`.
    CURLcode set_options(CURL* handle, const std::string& url, const curl_slist* headers,
                         Bytes request, detail::CurlBody& body,
                         std::array<char, CURL_ERROR_SIZE>& message) const {
        const char* data = request.empty() ? "" : reinterpret_cast<const char*>(request.data());
        CURLcode code = curl_easy_setopt(handle, CURLOPT_ERRORBUFFER, message.data());
        if (code == CURLE_OK) {
            code = curl_easy_setopt(handle, CURLOPT_URL, url.c_str());
        }
        if (code == CURLE_OK) {
            code = curl_easy_setopt(handle, CURLOPT_HTTPHEADER, headers);
        }
        if (code == CURLE_OK) {
            code = curl_easy_setopt(handle, CURLOPT_POSTFIELDSIZE_LARGE,
                                    static_cast<curl_off_t>(request.size()));
        }
        if (code == CURLE_OK) {
            code = curl_easy_setopt(handle, CURLOPT_POSTFIELDS, data);
        }
        if (code == CURLE_OK) {
            code = curl_easy_setopt(handle, CURLOPT_WRITEFUNCTION, detail::curl_write);
        }
        if (code == CURLE_OK) {
            code = curl_easy_setopt(handle, CURLOPT_WRITEDATA, &body);
        }
        if (code == CURLE_OK && setup_) {
            setup_(handle);
        }
        return code;
    }

    std::string url_;
    std::vector<std::string> headers_;
    Format format_ = Format::Binary;
    std::function<void(CURL*)> setup_;
    std::shared_ptr<detail::CurlPool> pool_;
};

} // namespace proto_packet
