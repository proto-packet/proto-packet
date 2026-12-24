#include <chrono>
#include <coroutine>
#include <cstddef>
#include <cstdint>
#include <future>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <thread>
#include <utility>
#include <variant>
#include <vector>

#include <curl/curl.h>

#include <proto_packet/async_curl.hpp>
#include <proto_packet/async_service.hpp>
#include <proto_packet/curl.hpp>
#include <proto_packet/httplib.hpp>
#include <proto_packet/threads.hpp>

#include "app/coroutines/library/book.hpp"
#include "app/coroutines/library/books.hpp"
#include "app/coroutines/library/empty.hpp"
#include "app/coroutines/library/library.hpp"
#include "server.hpp"
#include "test.hpp"

using app::coroutines::library::Book;
using app::coroutines::library::Books;
using app::coroutines::library::BooksClient;
using app::coroutines::library::BooksService;
using app::coroutines::library::Empty;
using app::coroutines::library::EmptyService;
using app::coroutines::library::LibraryClient;
using proto_packet::AsyncHttpTransport;
using proto_packet::AsyncLocalTransport;
using proto_packet::AsyncTransport;
using proto_packet::BlockingService;
using proto_packet::ClientError;
using proto_packet::ClientErrorKind;
using proto_packet::ClientResult;
using proto_packet::Format;
using proto_packet::HttpRequest;
using proto_packet::HttpResponse;
using proto_packet::HttpTransport;
using proto_packet::on_thread;
using proto_packet::ServiceErrorReason;
using proto_packet::ServiceResult;
using proto_packet::sync_wait;
using proto_packet::Task;
using proto_packet::ThreadTransport;

namespace {

/// An event that a coroutine waits for, like the ones of an IO loop.
class Event {
public:
    /// Checks if it is set already, which it isn't while a coroutine waits.
    bool await_ready() const noexcept {
        return is_set_;
    }

    void await_suspend(std::coroutine_handle<> waiter) noexcept {
        waiter_ = waiter;
    }

    void await_resume() noexcept {
        is_set_ = false;
    }

    /// Checks if a coroutine waits.
    bool is_awaited() const noexcept {
        return waiter_ != nullptr;
    }

    /// Goes on with the coroutine that waits.
    void set() {
        is_set_ = true;
        std::exchange(waiter_, nullptr).resume();
    }

private:
    std::coroutine_handle<> waiter_;
    bool is_set_ = false;
};

/// The books of the tests, whose context is the name of the caller.
class TestBooks : public Books<std::string> {
public:
    Task<ServiceResult<Book>> find(const std::string& context, std::uint32_t request) override {
        if (request == 0) {
            co_return proto_packet::ServiceError(ServiceErrorReason::NotFound, "no book 0");
        }
        if (request == 13) {
            throw std::runtime_error("an unlucky book");
        }
        const std::string title = co_await on_thread([&context] {
            return context + "'s book";
        });
        co_return Book{.id = request, .title = title};
    }

    Task<ServiceResult<std::uint32_t>> wait(const std::string&, std::uint32_t request) override {
        co_await event;
        co_return request + 1;
    }

    Task<ServiceResult<std::uint64_t>> handle(const std::string&, std::string request) override {
        co_return std::uint64_t{request.size()};
    }

    Task<ServiceResult<std::uint32_t>> old(const std::string&, std::uint32_t request) override {
        co_return request;
    }

    Event event;
};

/// The service without calls.
class TestEmpty : public Empty<> {};

/// Counts its `starts`, and gets the `value`.
Task<int> count_start(int& starts, int value) {
    ++starts;
    co_return value;
}

/// Adds the values of two tasks.
Task<int> add(Task<int> a, Task<int> b) {
    const int first = co_await std::move(a);
    co_return first + co_await std::move(b);
}

/// Halves the `value`, and fails with an exception when it is odd.
Task<int> halve(int value) {
    if (value % 2 != 0) {
        throw std::runtime_error("odd");
    }
    co_return value / 2;
}

/// Gets the message of the exception of the `task`.
template <typename T>
std::string failure(Task<T> task) {
    try {
        static_cast<void>(sync_wait(std::move(task)));
    } catch (const std::runtime_error& error) {
        return error.what();
    }
    return "";
}

/// Gets the context of a call from its `Authorization` header.
ServiceResult<std::string> authorize(std::string_view, std::string_view,
                                     const HttpRequest& request) {
    const std::optional<std::string_view> name = request.header("Authorization");
    if (!name) {
        return ServiceErrorReason::Unauthorized;
    }
    return std::string(*name);
}

/// Gets the status and the body of the `response`. (ex: `404 Not Found`)
std::string text(const HttpResponse& response) {
    return std::to_string(response.status) + " " +
           std::string(response.body.begin(), response.body.end());
}

/// Checks the calls of the `transport` to a server of the books, which doesn't serve the library.
void check_books(const AsyncTransport& transport) {
    const LibraryClient client(transport);
    CHECK_EQ(sync_wait(client.books().find(4)).value().title, "Ada's book");
    CHECK(sync_wait(client.books().find(0)).error().kind() == ClientErrorKind::Service);
    CHECK(sync_wait(client.count(1)).error().kind() == ClientErrorKind::Service);
}

/// The bytes of a request or a response of a probe.
using Payload = std::vector<std::uint8_t>;

/// Adds the calls of a probe to the `routes`.
///
/// # Note
/// - `echo` gets its request, `hold` too once it is `released`, and `port` the port of its connection.
void serve_probe(httplib::Server& routes, const std::shared_future<void>& released) {
    routes.Post("/probe/echo", [](const httplib::Request& request, httplib::Response& response) {
        response.set_content(request.body, "application/octet-stream");
    });
    routes.Post("/probe/hold",
                [released](const httplib::Request& request, httplib::Response& response) {
                    released.wait_for(std::chrono::seconds(10));
                    response.set_content(request.body, "application/octet-stream");
                });
    routes.Post("/probe/port", [](const httplib::Request& request, httplib::Response& response) {
        response.set_content(std::to_string(request.remote_port), "application/octet-stream");
    });
}

/// Starts the `call` of the probe with the `request`, which outlives it. Gets the future of its response.
std::future<ClientResult<Payload>> start_probe(const AsyncTransport& transport,
                                               std::string_view call, const Payload& request) {
    std::promise<ClientResult<Payload>> response;
    std::future<ClientResult<Payload>> future = response.get_future();
    proto_packet::start(transport.call("probe", call, request),
                        [response = std::move(response)](ClientResult<Payload> result) mutable {
                            response.set_value(std::move(result));
                        });
    return future;
}

/// Makes the `count` calls of a probe one after the other. Gets the threads they go on on.
Task<std::vector<std::thread::id>> probe_threads(const AsyncTransport& transport, int count) {
    std::vector<std::thread::id> threads;
    for (int i = 0; i < count; ++i) {
        CHECK((co_await transport.call("probe", "echo", {})).has_value());
        threads.push_back(std::this_thread::get_id());
    }
    co_return threads;
}

/// Makes the `echo` call of the probe at the `url` with a transport of its own.
Task<ClientResult<Payload>> probe_once(std::string url, Payload request) {
    const AsyncHttpTransport transport(std::move(url));
    co_return co_await transport.call("probe", "echo", request);
}

} // namespace

/// Checks that a task starts when it is awaited, and that it is only destroyed when it isn't.
TEST(tasks) {
    int starts = 0;
    Task<int> task = count_start(starts, 2);
    CHECK_EQ(starts, 0);
    Task<int> moved = std::move(task);
    CHECK_EQ(sync_wait(add(std::move(moved), count_start(starts, 3))), 5);
    CHECK_EQ(starts, 2);

    // a task that isn't awaited never starts
    task = count_start(starts, 4);
    task = count_start(starts, 5);
    CHECK_EQ(sync_wait(std::move(task)), 5);
    CHECK_EQ(starts, 3);

    CHECK_EQ(sync_wait(halve(4)), 2);
    CHECK_EQ(failure(halve(3)), "odd");
    CHECK_EQ(failure(add(halve(3), count_start(starts, 6))), "odd");
    CHECK_EQ(starts, 3);

    // a value that is only moved
    const auto pointer = []() -> Task<std::unique_ptr<int>> {
        co_return std::make_unique<int>(7);
    };
    CHECK_EQ(*sync_wait(pointer()), 7);

    // a task without a value
    const auto nothing = []() -> Task<std::monostate> {
        co_return std::monostate();
    };
    CHECK(sync_wait(nothing()) == std::monostate());
}

/// Checks a task that calls back where it ends.
TEST(task_callbacks) {
    Event event;
    const auto wait = [](Event& awaited) -> Task<int> {
        co_await awaited;
        co_return 8;
    };
    std::vector<int> values;
    const auto done = [&values](int value) {
        values.push_back(value);
    };
    proto_packet::start(wait(event), done);
    int starts = 0;
    proto_packet::start(count_start(starts, 9), done);
    CHECK(values == std::vector<int>{9});
    CHECK(event.is_awaited());
    event.set();
    CHECK(values == (std::vector<int>{9, 8}));
}

/// Checks the work on a thread of its own.
TEST(task_threads) {
    const std::thread::id here = std::this_thread::get_id();
    CHECK(sync_wait(on_thread([] {
              return std::this_thread::get_id();
          })) != here);
    const auto fails = []() -> int {
        throw std::runtime_error("no work");
    };
    CHECK_EQ(failure(on_thread(fails)), "no work");
}

/// Checks the calls of a client of coroutines, in each format.
TEST(coroutine_calls) {
    TestBooks books;
    const BooksService<std::string> service(books);
    for (const Format format : {Format::Binary, Format::Json}) {
        const AsyncLocalTransport<std::string> transport(service, "Ada", format);
        const BooksClient client(transport);
        const ClientResult<Book> found = sync_wait(client.find(4));
        CHECK(found.has_value());
        CHECK_EQ(found->id, 4U);
        CHECK_EQ(found->title, "Ada's book");
        CHECK_EQ(sync_wait(client.handle("four")).value(), 4U);

        const ClientResult<Book> missing = sync_wait(client.find(0));
        CHECK(missing.error().kind() == ClientErrorKind::Service);
        CHECK_EQ(proto_packet::to_string(missing.error()), "404 Not Found: no book 0");
        CHECK_EQ(failure(client.find(13)), "an unlucky book");
    }

    // a call or a request the service doesn't have
    const std::vector<std::uint8_t> bytes = {1, 2};
    const std::string context = "Ada";
    const auto handle = [&](std::string_view call) {
        return sync_wait(service.handle(context, call, Format::Binary, bytes)).error().reason();
    };
    CHECK(handle("find") == ServiceErrorReason::BadRequest);
    CHECK(handle("lose") == ServiceErrorReason::NotFound);
    const AsyncLocalTransport<std::string> transport(service, "Ada");
    CHECK(sync_wait(transport.call("library.Shelves", "find", bytes)).error().kind() ==
          ClientErrorKind::Service);

    // a service without calls
    TestEmpty empty;
    const EmptyService<> empty_service(empty);
    CHECK(empty_service.calls().empty());
    CHECK(sync_wait(empty_service.handle({}, "find", Format::Binary, bytes)).error().reason() ==
          ServiceErrorReason::NotFound);
}

/// Checks that a call that waits doesn't block the thread, and that another call goes on.
TEST(coroutine_waits) {
    TestBooks books;
    const BooksService<std::string> service(books);
    const AsyncLocalTransport<std::string> transport(service, "Ada");
    const BooksClient client(transport);
    std::optional<ClientResult<std::uint32_t>> waited;
    proto_packet::start(client.wait(1), [&waited](ClientResult<std::uint32_t> result) {
        waited.emplace(std::move(result));
    });
    CHECK(books.event.is_awaited());
    CHECK_EQ(sync_wait(client.handle("go on")).value(), 5U);
    CHECK(!waited.has_value());
    books.event.set();
    CHECK(waited.has_value() && waited->has_value());
    CHECK_EQ(waited.has_value() ? **waited : 0U, 2U);
}

/// Checks the HTTP response of each kind of request of a service of coroutines.
TEST(coroutine_routes) {
    TestBooks books;
    const BooksService<std::string> service(books);
    const std::vector<proto_packet::HttpHeader> headers = {
        {.name = "authorization", .value = "Ada"},
    };
    const std::string body = "4";
    const std::string unlucky = "13";
    HttpRequest request = {
        .method = "POST",
        .path = "/library.Books/find",
        .query = "fmt=json",
        .content_type = std::nullopt,
        .headers = headers,
        .body = {reinterpret_cast<const std::uint8_t*>(body.data()), body.size()},
    };
    const auto respond = [&service](const HttpRequest& sent) {
        return text(sync_wait(proto_packet::handle_http_async(service, authorize, sent)));
    };
    CHECK_EQ(respond(request), R"(200 {"id":4,"title":"Ada's book"})");

    HttpRequest changed = request;
    changed.path = "/library.Books/lose";
    CHECK_EQ(respond(changed), "404 Not Found");
    changed = request;
    changed.method = "GET";
    CHECK_EQ(respond(changed), "405 Method Not Allowed");
    changed = request;
    changed.headers = {};
    CHECK_EQ(respond(changed), "401 Unauthorized");
    changed = request;
    changed.query = "fmt=yaml";
    CHECK_EQ(respond(changed), "415 Unsupported Media Type");
    changed = request;
    changed.body = {};
    CHECK(respond(changed).starts_with("400 Bad Request: "));
    changed = request;
    changed.body = {reinterpret_cast<const std::uint8_t*>(unlucky.data()), unlucky.size()};
    CHECK_EQ(respond(changed), "500 Internal Server Error");

    TestEmpty empty;
    const EmptyService<> empty_service(empty);
    changed.path = "/library.Empty/find";
    CHECK_EQ(text(sync_wait(proto_packet::handle_http_async(empty_service, changed))),
             "404 Not Found");
}

/// Checks the clients of coroutines of an HTTP server, which waits for each call of its service.
TEST(coroutine_http) {
    CHECK_EQ(curl_global_init(CURL_GLOBAL_DEFAULT), CURLE_OK);
    TestBooks books;
    const BooksService<std::string> service(books);
    const BlockingService<std::string> blocking(service);
    const test::Server server([&blocking](httplib::Server& routes) {
        proto_packet::serve(routes, blocking, authorize);
    });
    const HttpTransport http = HttpTransport(server.url()).with_header("Authorization", "Ada");
    const AsyncHttpTransport async_http =
        AsyncHttpTransport(server.url()).with_header("Authorization", "Ada");
    for (const Format format : {Format::Binary, Format::Json}) {
        const HttpTransport formatted = http.with_format(format);
        const ThreadTransport with_threads(formatted);
        CHECK(with_threads.format() == format);
        check_books(with_threads);
        const AsyncHttpTransport with_loop = async_http.with_format(format);
        CHECK(with_loop.format() == format);
        check_books(with_loop);
    }
}

/// Checks that a transport and its copies make their calls on one thread, and many at once.
TEST(coroutine_http_loop) {
    CHECK_EQ(curl_global_init(CURL_GLOBAL_DEFAULT), CURLE_OK);
    std::promise<void> release;
    const std::shared_future<void> released = release.get_future().share();
    const test::Server server([&released](httplib::Server& routes) {
        serve_probe(routes, released);
    });
    const Payload request = {1, 2, 3};

    // one thread, which isn't this one, and one connection for the calls one after the other
    const AsyncHttpTransport transport(server.url());
    const AsyncHttpTransport copy = transport.with_header("X-Copy", "1");
    const std::vector<std::thread::id> threads = sync_wait(probe_threads(transport, 20));
    CHECK(threads == std::vector<std::thread::id>(20, threads.front()));
    CHECK(threads.front() != std::this_thread::get_id());
    CHECK(sync_wait(probe_threads(copy, 1)).front() == threads.front());
    const Payload port = sync_wait(transport.call("probe", "port", {})).value();
    CHECK_EQ(sync_wait(copy.call("probe", "port", {})).value(), port);

    // the calls that wait don't hold up the others, even the first ones, and outlive their transport
    std::optional<AsyncHttpTransport> brief(server.url());
    std::vector<std::future<ClientResult<Payload>>> held;
    held.push_back(start_probe(transport, "hold", request));
    held.push_back(start_probe(copy, "hold", request));
    held.push_back(start_probe(*brief, "hold", request));
    CHECK_EQ(sync_wait(transport.call("probe", "echo", request)).value(), request);
    CHECK_EQ(sync_wait(brief->call("probe", "echo", request)).value(), request);
    CHECK(held.back().wait_for(std::chrono::seconds(0)) == std::future_status::timeout);
    brief.reset();
    release.set_value();
    for (std::future<ClientResult<Payload>>& response : held) {
        CHECK_EQ(response.get().value(), request);
    }

    // a transport that ends on its own thread
    CHECK_EQ(sync_wait(probe_once(server.url(), request)).value(), request);

    // more calls at once than connections
    const AsyncHttpTransport narrow(server.url(), [](CURLM* handle) {
        curl_multi_setopt(handle, CURLMOPT_MAX_TOTAL_CONNECTIONS, 4L);
    });
    std::vector<Payload> requests;
    requests.reserve(200);
    for (std::uint8_t i = 0; i < 200; ++i) {
        requests.emplace_back(std::size_t{i} * 100, i);
    }
    std::vector<std::future<ClientResult<Payload>>> responses;
    responses.reserve(requests.size());
    for (const Payload& sent : requests) {
        responses.push_back(start_probe(narrow, "echo", sent));
    }
    for (std::size_t i = 0; i < requests.size(); ++i) {
        CHECK_EQ(responses[i].get().value(), requests[i]);
    }
}

/// Checks the errors of the calls that a transport can't make.
TEST(coroutine_http_errors) {
    CHECK_EQ(curl_global_init(CURL_GLOBAL_DEFAULT), CURLE_OK);
    std::promise<void> release;
    const std::shared_future<void> released = release.get_future().share();
    const test::Server server([&released](httplib::Server& routes) {
        serve_probe(routes, released);
    });
    const Payload request = {1, 2, 3};
    const auto error_of = [&request](const AsyncTransport& transport, std::string_view call) {
        return sync_wait(transport.call("probe", call, request)).error();
    };
    const AsyncHttpTransport transport(server.url());
    CHECK(error_of(AsyncHttpTransport("ftp://localhost"), "echo") ==
          ClientError::transport("invalid base URL"));
    CHECK(error_of(AsyncHttpTransport("http://127.0.0.1:1"), "echo").kind() ==
          ClientErrorKind::Transport);
    CHECK(error_of(transport, "lose") == ClientError(ServiceErrorReason::NotFound));
    CHECK(error_of(transport.with_max_response_bytes(2), "echo") ==
          ClientError::transport("response exceeds size limit"));

    // the setups of a call
    const AsyncHttpTransport timed = transport.with_setup([](CURL* handle) {
        curl_easy_setopt(handle, CURLOPT_TIMEOUT_MS, 50L);
    });
    CHECK(error_of(timed, "hold").kind() == ClientErrorKind::Transport);
    release.set_value();
    CHECK_EQ(failure(transport
                         .with_setup([](CURL*) {
                             throw std::runtime_error("no setup");
                         })
                         .call("probe", "echo", request)),
             "no setup");

    // a call whose handle libcurl doesn't take
    CURLM* const other = curl_multi_init();
    const AsyncHttpTransport taken = transport.with_setup([other](CURL* handle) {
        curl_multi_add_handle(other, handle);
    });
    CHECK(error_of(taken, "echo") ==
          ClientError::transport(curl_multi_strerror(CURLM_ADDED_ALREADY)));
    curl_multi_cleanup(other);

    // the transport goes on after them
    CHECK_EQ(sync_wait(transport.call("probe", "echo", request)).value(), request);
}
