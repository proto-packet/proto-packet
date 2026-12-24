#pragma once

#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <functional>
#include <limits>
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

/// The idle handles of a transport and its copies, which keep their connections for the next calls.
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
    std::size_t limit = 0;
    bool too_large = false;
    bool out_of_memory = false;
};

/// Appends the `count` bytes of the `data` to the [CurlBody] that is the `state`.
inline std::size_t curl_write(char* data, std::size_t size, std::size_t count, void* state) {
    auto* body = static_cast<CurlBody*>(state);
    if (size != 0 && count > (std::numeric_limits<std::size_t>::max)() / size) {
        body->too_large = true;
        return 0;
    }
    const std::size_t len = size * count;
    if (len > body->limit - body->data.size()) {
        body->too_large = true;
        return 0;
    }
    try {
        body->data.insert(body->data.end(), reinterpret_cast<const std::uint8_t*>(data),
                          reinterpret_cast<const std::uint8_t*>(data) + len);
    } catch (...) {
        body->out_of_memory = true;
        return 0;
    }
    return len;
}

/// A call of a transport, with what its handle refers to until the call ends.
struct CurlCall {
    CurlHandle handle{nullptr, curl_easy_cleanup};
    CurlHeaders headers{nullptr, curl_slist_free_all};
    CurlBody body;
    std::array<char, CURL_ERROR_SIZE> message{};
};

/// Checks if `c` is an RFC 9110 header token character.
constexpr bool is_http_tchar(char c) noexcept {
    if ((c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9')) {
        return true;
    }
    constexpr std::string_view special = "!#$%&'*+-.^_`|~";
    return special.find(c) != std::string_view::npos;
}

/// Checks if a header `name` is a non-empty HTTP token.
constexpr bool is_valid_header_name(std::string_view name) noexcept {
    return !name.empty() && std::ranges::all_of(name, is_http_tchar);
}

/// Checks if a header `value` contains no CR, LF, NUL, or other control characters.
constexpr bool is_valid_header_value(std::string_view value) noexcept {
    return std::ranges::all_of(value, [](char c) {
        const auto byte = static_cast<unsigned char>(c);
        return (byte >= 0x20 && byte != 0x7F) || c == '\t';
    });
}

/// Checks if `segment` is a single safe URL path segment.
constexpr bool is_valid_url_segment(std::string_view segment) noexcept {
    if (segment.empty() || segment == "." || segment == "..") {
        return false;
    }
    return std::ranges::all_of(segment, [](char c) {
        const auto byte = static_cast<unsigned char>(c);
        return byte > 0x20 && byte != 0x7F && c != '/' && c != '\\' && c != '?' && c != '#' &&
               c != '%';
    });
}

/// Checks if the scheme of the `base` URL is HTTPS.
constexpr bool is_https_url(std::string_view base) noexcept {
    return base.size() >= 8 && equal_ignoring_ascii_case(slice(base, 0, 8), "https://");
}

/// Checks if `base` is an HTTP or HTTPS base URL without query, fragment, or control characters.
constexpr bool is_valid_base_url(std::string_view base) noexcept {
    std::size_t scheme_len = 0;
    if (base.size() >= 7 && equal_ignoring_ascii_case(slice(base, 0, 7), "http://")) {
        scheme_len = 7;
    } else if (is_https_url(base)) {
        scheme_len = 8;
    } else {
        return false;
    }
    if (base.size() <= scheme_len || base[scheme_len] == '/') {
        return false;
    }
    return std::ranges::all_of(base, [](char c) {
        const auto byte = static_cast<unsigned char>(c);
        return byte > 0x20 && byte != 0x7F && c != '?' && c != '#';
    });
}

/// Gets the error of a response with the `status` and the `body`, which isn't a success.
///
/// A status that is a reason is a service error, with a UTF-8 body preserved as its message.
inline ClientError curl_status_error(long status, const std::vector<std::uint8_t>& body) {
    const std::optional<ServiceErrorReason> reason =
        status > 0 && status <= UINT16_MAX
            ? reason_from_status_code(static_cast<std::uint16_t>(status))
            : std::nullopt;
    if (!reason) {
        return ClientError::transport("unexpected status: " + std::to_string(status));
    }
    const std::string_view text(reinterpret_cast<const char*>(body.data()), body.size());
    if (text.empty() || !is_utf8(text)) {
        return *reason;
    }
    const std::string_view phrase = reason_phrase(*reason);
    if (text.starts_with(phrase)) {
        const std::string_view rest = text.substr(phrase.size());
        if (rest.empty()) {
            return *reason;
        }
        if (rest.starts_with(": ")) {
            return ServiceError(*reason, std::string(rest.substr(2)));
        }
    }
    return ServiceError(*reason, std::string(text));
}

/// Ends the `call`, which libcurl made with the `code`, and gives its handle back to the `pool`.
///
/// Gets the response.
inline ClientResult<std::vector<std::uint8_t>> curl_end(CurlCall& call, CurlPool& pool,
                                                        CURLcode code) {
    long status = 0;
    if (code == CURLE_OK) {
        code = curl_easy_getinfo(call.handle.get(), CURLINFO_RESPONSE_CODE, &status);
    }
    pool.give(std::move(call.handle));
    if (call.body.out_of_memory) {
        throw std::bad_alloc();
    }
    if (call.body.too_large) {
        return ClientError::transport("response exceeds size limit");
    }
    if (code != CURLE_OK) {
        return ClientError::transport(call.message[0] != '\0'
                                          ? std::string(call.message.data())
                                          : std::string(curl_easy_strerror(code)));
    }
    if (status != 200) {
        return curl_status_error(status, call.body.data);
    }
    return std::move(call.body.data);
}

} // namespace proto_packet::detail

namespace proto_packet {

/// A transport that calls a service over HTTP with libcurl, like `handle_http` answers it.
///
/// # Note
/// - Each call is a `POST` of its request to `{url}/{name}/{call}`, with the media type of its format.
/// - Redirects are disabled and default connection and request timeouts are set before `setup`.
/// - An error is the reason of its status, with the body after its reason phrase as its message.
/// - A status that isn't a reason, and a call libcurl can't make, are `Transport` errors.
/// - A transport and its copies keep their connections for the next calls, and can call on many threads.
/// - The program calls `curl_global_init` before the first call, as libcurl needs.
class HttpTransport final : public Transport {
public:
    /// The default maximum response size in bytes.
    static constexpr std::size_t default_max_response_bytes = std::size_t{64} << 20;

    /// Creates a new `HttpTransport` of the services at the `url`. (ex: `https://example.com/api`)
    explicit HttpTransport(std::string url)
        : url_(std::move(url)), pool_(std::make_shared<detail::CurlPool>()) {
        while (url_.ends_with('/')) {
            url_.pop_back();
        }
    }

    /// Gets a copy that sends the header with the `name` and the `value` with every call. (ex: `Authorization`)
    HttpTransport with_header(std::string_view name, std::string_view value) const {
        HttpTransport copy = *this;
        copy.headers_.emplace_back(std::string(name), std::string(value));
        return copy;
    }

    /// Gets a copy in the `format`, which is binary by default.
    HttpTransport with_format(Format format) const {
        HttpTransport copy = *this;
        copy.format_ = format;
        return copy;
    }

    /// Gets a copy with a maximum response size of `max_bytes`, or the default when 0.
    HttpTransport with_max_response_bytes(std::size_t max_bytes) const {
        HttpTransport copy = *this;
        copy.max_response_bytes_ = max_bytes;
        return copy;
    }

    /// Gets a copy whose `setup` sets more options of the handle of each call. (ex: a timeout)
    ///
    /// # Note
    /// - The `setup` runs after the options of the call are set, and can run on many threads at once.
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
        detail::CurlCall made;
        if (std::optional<ClientError> error = prepare(made, service, call, request)) {
            return std::move(*error);
        }
        return detail::curl_end(made, *pool_, curl_easy_perform(made.handle.get()));
    }

private:
    friend class AsyncHttpTransport;

    /// Prepares the `made` call, which calls the `call` of the `service` with the `request`.
    ///
    /// Gets the error of a call that can't be made.
    std::optional<ClientError> prepare(detail::CurlCall& made, std::string_view service,
                                       std::string_view call, Bytes request) const {
        if (format_ != Format::Binary && format_ != Format::Json) {
            return ClientError::transport("invalid format");
        }
        if (!detail::is_valid_base_url(url_)) {
            return ClientError::transport("invalid base URL");
        }
        if (!detail::is_valid_url_segment(service)) {
            return ClientError::transport("invalid service name");
        }
        if (!detail::is_valid_url_segment(call)) {
            return ClientError::transport("invalid call name");
        }
        for (const auto& [name, value] : headers_) {
            if (!detail::is_valid_header_name(name) || !detail::is_valid_header_value(value)) {
                return ClientError::transport("invalid HTTP header");
            }
        }
        made.handle = pool_->take();
        made.headers = header_list();
        if (made.handle == nullptr || made.headers == nullptr) {
            return ClientError::transport("libcurl can't make a handle");
        }
        made.body.limit =
            max_response_bytes_ == 0 ? default_max_response_bytes : max_response_bytes_;
        const std::string url = url_ + "/" + std::string(service) + "/" + std::string(call);
        const CURLcode code = set_options(made, url, request);
        if (code != CURLE_OK) {
            return detail::curl_end(made, *pool_, code).error();
        }
        return std::nullopt;
    }

    /// Gets the list of the headers of a call, which is null when libcurl can't make it.
    ///
    /// Without the `Expect` header, libcurl sends a large request without waiting for the server.
    detail::CurlHeaders header_list() const {
        detail::CurlHeaders list(nullptr, curl_slist_free_all);
        bool ok = true;
        for (const auto& [name, value] : headers_) {
            if (!detail::equal_ignoring_ascii_case(name, "Content-Type")) {
                std::string line;
                line.reserve(name.size() + 2 + value.size());
                line += name;
                line += ": ";
                line += value;
                ok = ok && append(list, line.c_str());
            }
        }
        const std::string content_type = "Content-Type: " + std::string(media_type(format_));
        ok = ok && append(list, content_type.c_str());
        ok = ok && append(list, "Expect:");
        if (!ok) {
            list.reset();
        }
        return list;
    }

    /// Appends the `line` to the `list`. Returns false when libcurl can't append it.
    static bool append(detail::CurlHeaders& list, const char* line) {
        curl_slist* const old = list.release();
        curl_slist* const appended = curl_slist_append(old, line);
        if (appended == nullptr) {
            curl_slist_free_all(old);
            return false;
        }
        list.reset(appended);
        return true;
    }

    /// Sets the options of the handle of the `made` call to the `url`.
    CURLcode set_options(detail::CurlCall& made, const std::string& url, Bytes request) const {
        CURL* const handle = made.handle.get();
        const char* data = request.empty() ? "" : reinterpret_cast<const char*>(request.data());
        CURLcode code = curl_easy_setopt(handle, CURLOPT_ERRORBUFFER, made.message.data());
        if (code == CURLE_OK) {
            code = curl_easy_setopt(handle, CURLOPT_FOLLOWLOCATION, 0L);
        }
        if (code == CURLE_OK) {
#if defined(LIBCURL_VERSION_NUM) && LIBCURL_VERSION_NUM >= 0x075500
            code = curl_easy_setopt(handle, CURLOPT_PROTOCOLS_STR, "http,https");
#else
            code = curl_easy_setopt(handle, CURLOPT_PROTOCOLS,
                                    static_cast<long>(CURLPROTO_HTTP | CURLPROTO_HTTPS));
#endif
        }
        if (code == CURLE_OK) {
            code = curl_easy_setopt(handle, CURLOPT_CONNECTTIMEOUT, 10L);
        }
        if (code == CURLE_OK) {
            code = curl_easy_setopt(handle, CURLOPT_TIMEOUT, 30L);
        }
        if (code == CURLE_OK) {
            // a call waits to learn if it can share the connection of another one, as with HTTP/2
            // - The handshake of HTTPS tells. Without one, the wait would be for a whole response.
            code = curl_easy_setopt(handle, CURLOPT_PIPEWAIT, detail::is_https_url(url_) ? 1L : 0L);
        }
        if (code == CURLE_OK) {
            code = curl_easy_setopt(handle, CURLOPT_URL, url.c_str());
        }
        if (code == CURLE_OK) {
            code = curl_easy_setopt(handle, CURLOPT_HTTPHEADER, made.headers.get());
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
            code = curl_easy_setopt(handle, CURLOPT_WRITEDATA, &made.body);
        }
        if (code == CURLE_OK && setup_) {
            setup_(handle);
        }
        return code;
    }

    std::string url_;
    std::vector<std::pair<std::string, std::string>> headers_;
    Format format_ = Format::Binary;
    std::size_t max_response_bytes_ = default_max_response_bytes;
    std::function<void(CURL*)> setup_;
    std::shared_ptr<detail::CurlPool> pool_;
};

} // namespace proto_packet
