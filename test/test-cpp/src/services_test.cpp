#include <algorithm>
#include <array>
#include <charconv>
#include <chrono>
#include <cstdint>
#include <fstream>
#include <initializer_list>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <system_error>
#include <thread>
#include <tuple>
#include <utility>
#include <variant>
#include <vector>

#include <proto_packet/curl.hpp>
#include <proto_packet/httplib.hpp>
#include <proto_packet/service.hpp>

#include "app/model/names/context.hpp"
#include "app/model/names/finder.hpp"
#include "app/model/names/members.hpp"
#include "enums/colors/color.hpp"
#include "server.hpp"
#include "services/greet_request.hpp"
#include "services/greet_response.hpp"
#include "services/greeter.hpp"
#include "services/names.hpp"
#include "services/silent.hpp"
#include "structs/nested/point.hpp"
#include "sub_services/carts.hpp"
#include "sub_services/items.hpp"
#include "sub_services/shop.hpp"
#include "sub_services/sub_names.hpp"
#include "test.hpp"

using app::model::names::Context;
using app::model::names::Finder;
using app::model::names::FinderService;
using app::model::names::Members;
using app::model::names::MembersClient;
using app::model::names::MembersService;
using enums::colors::Color;
using proto_packet::ClientError;
using proto_packet::ClientErrorKind;
using proto_packet::ClientResult;
using proto_packet::Format;
using proto_packet::HttpHeader;
using proto_packet::HttpRequest;
using proto_packet::HttpResponse;
using proto_packet::HttpTransport;
using proto_packet::LocalTransport;
using proto_packet::ServiceError;
using proto_packet::ServiceErrorReason;
using proto_packet::ServiceResult;
using services::GreeterClient;
using services::GreeterService;
using services::GreetRequest;
using services::GreetResponse;
using services::NamesClient;
using services::NamesService;
using services::SilentService;
using sub_services::CartsService;
using sub_services::ItemsService;
using sub_services::ShopClient;
using sub_services::SubNamesClient;

// `Point` is a global type of CoreFoundation, which httplib includes on macOS.
using NestedPoint = structs::nested::Point;

namespace {

/// The bytes of a request or a response.
using Bytes = std::vector<std::uint8_t>;

/// The greeter of the tests.
class TestGreeter : public services::Greeter<> {
public:
    ServiceResult<GreetResponse> greet(const std::monostate&, GreetRequest request) override {
        if (!request.name) {
            return ServiceErrorReason::BadRequest;
        }
        GreetResponse response;
        response.greeting = "Hello, " + *request.name + "!";
        return response;
    }

    ServiceResult<NestedPoint> step(const std::monostate&, NestedPoint request) override {
        return NestedPoint{.x = request.x + 1, .y = request.y + 1};
    }

    ServiceResult<std::optional<Color>> color(const std::monostate&,
                                              std::uint16_t request) override {
        if (request == 0) {
            return std::optional<Color>();
        }
        return std::optional<Color>(static_cast<Color>(request));
    }

    ServiceResult<std::uint64_t> sum(const std::monostate&,
                                     std::vector<std::uint32_t> request) override {
        std::uint64_t total = 0;
        for (const std::uint32_t number : request) {
            total += number;
        }
        return total;
    }
};

/// A greeter of the tests whose `step` throws an exception that isn't a service error.
class ThrowingGreeter final : public TestGreeter {
public:
    ServiceResult<NestedPoint> step(const std::monostate&, NestedPoint) override {
        throw std::runtime_error("broken");
    }
};

/// The service of the tests with calls named like keywords and like the functions of its wrapper.
class TestNames final : public services::Names<> {
public:
    ServiceResult<std::uint32_t> type(const std::monostate&, std::uint32_t request) override {
        return request + 1;
    }

    ServiceResult<std::uint32_t> self(const std::monostate&, std::uint32_t request) override {
        return request + 2;
    }

    ServiceResult<std::uint32_t> handle(const std::monostate&, std::uint32_t request) override {
        return request + 3;
    }

    ServiceResult<std::uint32_t> new_(const std::monostate&, std::uint32_t request) override {
        return request + 4;
    }
};

/// The items of the tests, whose prices are 100 times their numbers.
class TestItems final : public sub_services::Items<> {
public:
    ServiceResult<std::uint64_t> price(const std::monostate&, std::uint32_t request) override {
        return std::uint64_t{request} * 100;
    }
};

/// The carts of the tests, which have one more item than their numbers.
class TestCarts final : public sub_services::Carts<> {
public:
    ServiceResult<std::uint32_t> count(const std::monostate&, std::uint32_t request) override {
        return request + 1;
    }
};

/// The service of the tests with a context, which is the number its calls add to a request.
class AddingNames final : public services::Names<std::uint32_t> {
public:
    ServiceResult<std::uint32_t> type(const std::uint32_t& context,
                                      std::uint32_t request) override {
        return request + context;
    }

    ServiceResult<std::uint32_t> self(const std::uint32_t& context,
                                      std::uint32_t request) override {
        return request + context;
    }

    ServiceResult<std::uint32_t> handle(const std::uint32_t& context,
                                        std::uint32_t request) override {
        return request + context;
    }

    ServiceResult<std::uint32_t> new_(const std::uint32_t& context,
                                      std::uint32_t request) override {
        return request + context;
    }
};

/// The authorizer of the tests, whose key is the number that is the context.
///
/// # Note
/// - The `new` call needs a key of at least 100.
ServiceResult<std::uint32_t> authorize_number_key(std::string_view service, std::string_view call,
                                                  const HttpRequest& request) {
    CHECK_EQ(service, std::string_view("services.Names"));
    const std::optional<std::string_view> key = request.header("authorization");
    std::uint32_t number = 0;
    if (!key || std::from_chars(key->data(), key->data() + key->size(), number).ec != std::errc()) {
        return ServiceErrorReason::Unauthorized;
    }
    if (call == "new" && number < 100) {
        return ServiceErrorReason::Forbidden;
    }
    return number;
}

/// The service of the tests without calls.
class TestSilent final : public services::Silent<> {};

/// The service of the tests that is renamed in C++.
class TestFinder final : public Finder<> {
public:
    ServiceResult<std::uint32_t> find(const std::monostate&, std::uint32_t request) override {
        return request * 2;
    }
};

/// The service of the tests with calls named like C++ keywords, the functions of its dispatcher and
/// its context.
class TestMembers final : public Members<> {
public:
    ServiceResult<std::uint32_t> delete_(const std::monostate&, std::uint32_t request) override {
        return request + 1;
    }

    ServiceResult<std::uint32_t> assert_(const std::monostate&, std::uint32_t request) override {
        return request + 2;
    }

    ServiceResult<std::uint32_t> name(const std::monostate&, std::uint32_t request) override {
        return request + 3;
    }

    ServiceResult<std::uint32_t> calls(const std::monostate&, std::uint32_t request) override {
        return request + 4;
    }

    ServiceResult<std::uint32_t> service(const std::monostate&, std::uint32_t request) override {
        return request + 5;
    }

    ServiceResult<Context> context(const std::monostate&, Context request) override {
        return Context{.value = request.value + 6};
    }

    ServiceResult<std::uint32_t> transport(const std::monostate&, std::uint32_t request) override {
        return request + 7;
    }
};

/// The transport of the tests that answers every call with the same response, in its format.
class FixedTransport final : public proto_packet::Transport {
public:
    FixedTransport(Format format, Bytes response)
        : format_(format), response_(std::move(response)) {}

    Format format() const noexcept override {
        return format_;
    }

    ClientResult<Bytes> call(std::string_view, std::string_view, proto_packet::Bytes) const override {
        return response_;
    }

private:
    Format format_;
    Bytes response_;
};

/// Gets the bytes of the `text`.
Bytes bytes_of(std::string_view text) {
    return {text.begin(), text.end()};
}

/// Gets the text of the `bytes`.
std::string text_of(const Bytes& bytes) {
    return {bytes.begin(), bytes.end()};
}

/// Encodes the `value` of a generated type.
template <typename T>
Bytes encoded(const T& value) {
    return *proto_packet::encode(value);
}

/// Gets the value of the `result`, which has one.
template <typename T>
T value_of(ServiceResult<T> result) {
    if (!result) {
        test::fail(__FILE__, __LINE__, "failed: " + proto_packet::to_string(result.error()));
    }
    return *std::move(result);
}

/// Gets the reason of the error of the `result`, which has one.
template <typename T>
ServiceErrorReason reason_of(const ServiceResult<T>& result) {
    CHECK(!result.has_value());
    return result.error().reason();
}

/// Gets the value of the `result` of a client, which has one.
template <typename T>
T value_of(ClientResult<T> result) {
    if (!result) {
        test::fail(__FILE__, __LINE__, "failed: " + proto_packet::to_string(result.error()));
    }
    return *std::move(result);
}

/// Gets the reason of the error of the service of the `result` of a client, which has one.
template <typename T>
ServiceErrorReason reason_of(const ClientResult<T>& result) {
    CHECK(!result.has_value());
    const std::optional<ServiceError>& error = result.error().service_error();
    if (!error) {
        test::fail(__FILE__, __LINE__,
                   "expected a service error: " + proto_packet::to_string(result.error()));
    }
    return error->reason();
}

/// Handles the `call` with the binary `request` with the `service`.
ServiceResult<Bytes> handle_binary(const proto_packet::Service<>& service, std::string_view call,
                                   const Bytes& request) {
    return service.handle({}, call, Format::Binary, request);
}

/// Handles the `call` with the JSON `request` with the `service`.
ServiceResult<Bytes> handle_json(const proto_packet::Service<>& service, std::string_view call,
                                 std::string_view request) {
    return service.handle({}, call, Format::Json, bytes_of(request));
}

/// Handles the HTTP request with the `method` of the `body` to the `path` of the `service`.
HttpResponse send(const proto_packet::Service<>& service, std::string_view method,
                  std::string_view path, std::string_view query,
                  std::optional<std::string_view> content_type, const Bytes& body) {
    return proto_packet::handle_http(service, {
                                                  .method = method,
                                                  .path = path,
                                                  .query = query,
                                                  .content_type = content_type,
                                                  .headers = {},
                                                  .body = body,
                                              });
}

/// Handles the HTTP `POST` of the `body` to the `path` of the `service`.
HttpResponse post(const proto_packet::Service<>& service, std::string_view path,
                  std::string_view query, std::optional<std::string_view> content_type,
                  const Bytes& body) {
    return send(service, "POST", path, query, content_type, body);
}

/// Handles the HTTP `POST` of the `body` to the `path` of the `service` with the `key`, once the test authorizer authorizes it.
HttpResponse post_with_key(const proto_packet::Service<std::uint32_t>& service,
                           std::string_view path, std::string_view query,
                           std::optional<std::string_view> key, const Bytes& body) {
    std::vector<HttpHeader> headers;
    if (key) {
        headers.push_back({.name = "Authorization", .value = *key});
    }
    return proto_packet::handle_http(service, authorize_number_key,
                                     {
                                         .method = "POST",
                                         .path = path,
                                         .query = query,
                                         .content_type = std::nullopt,
                                         .headers = headers,
                                         .body = body,
                                     });
}

/// A vector of `test/vectors/services.jsonl`.
struct ServiceVector {
    /// The name of the service.
    std::string service;

    /// The name of the call.
    std::string call;

    /// The name of the format.
    std::string format;

    /// The request, which is hex when it is binary and text when it is JSON.
    std::string request;

    /// The response, like the request, when the call works.
    std::optional<std::string> response;

    /// The HTTP status of the error, when the call fails.
    std::uint16_t status = 0;
};

/// Reads the vector on the `line`.
ServiceVector read_service_vector(std::string_view line) {
    ServiceVector vector;
    proto_packet::JsonReader in(line);
    const proto_packet::Error error =
        proto_packet::codec::read_object(in, [&](std::string_view key) {
            if (key == "service") {
                return in.string(vector.service);
            }
            if (key == "call") {
                return in.string(vector.call);
            }
            if (key == "format") {
                return in.string(vector.format);
            }
            if (key == "request") {
                return in.string(vector.request);
            }
            if (key == "response") {
                return in.string(vector.response.emplace());
            }
            if (key == "status") {
                proto_packet::JsonNumber number;
                const proto_packet::Error found = in.number(number);
                vector.status = static_cast<std::uint16_t>(number.u);
                return found;
            }
            return in.skip();
        });
    CHECK_EQ(error, proto_packet::Error::None);
    return vector;
}

/// Gets the bytes of the `text` of a vector in the `format`.
Bytes vector_bytes(Format format, std::string_view text) {
    return format == Format::Binary ? test::bytes(text) : bytes_of(text);
}

} // namespace

/// A service has the name of its schema type, and the names of its calls without the reserved ones.
TEST(service_names) {
    TestGreeter greeter;
    const GreeterService service(greeter);
    CHECK_EQ(service.name(), std::string_view("services.Greeter"));
    CHECK(std::ranges::equal(service.calls(),
                             std::array<std::string_view, 4>{"greet", "step", "color", "sum"}));
    CHECK(&service.service() == &greeter);
    TestNames names;
    CHECK(std::ranges::equal(NamesService(names).calls(),
                             std::array<std::string_view, 4>{"type", "self", "handle", "new"}));
    TestSilent silent;
    CHECK(SilentService(silent).calls().empty());
}

/// A call decodes its request and encodes its response, which can be of any type.
TEST(service_calls) {
    TestGreeter greeter;
    const GreeterService service(greeter);

    GreetRequest request;
    request.name = "Ada";
    const Bytes response = value_of(handle_binary(service, "greet", encoded(request)));
    CHECK(proto_packet::decode<GreetResponse>(response)->greeting == "Hello, Ada!");

    const Bytes stepped = value_of(handle_binary(service, "step", {1, 0, 0, 0, 2, 0, 0, 0}));
    CHECK(*proto_packet::decode<NestedPoint>(stepped) == (NestedPoint{.x = 2, .y = 3}));

    // a response is any type, like a request: an optional enum is its tag number, or zero
    CHECK_EQ(value_of(handle_binary(service, "color", {2, 0})), (Bytes{2, 0}));
    CHECK_EQ(value_of(handle_binary(service, "color", {0, 0})), (Bytes{0, 0}));

    // a list is its elements
    CHECK_EQ(value_of(handle_binary(service, "sum", {1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0})),
             (Bytes{6, 0, 0, 0, 0, 0, 0, 0}));
}

/// Each reason of an error is an HTTP status, which it is shown as and answered with.
TEST(service_error_reasons) {
    const std::array<std::pair<ServiceErrorReason, std::string_view>, 14> reasons = {{
        {ServiceErrorReason::BadRequest, "400 Bad Request"},
        {ServiceErrorReason::Unauthorized, "401 Unauthorized"},
        {ServiceErrorReason::Forbidden, "403 Forbidden"},
        {ServiceErrorReason::NotFound, "404 Not Found"},
        {ServiceErrorReason::MethodNotAllowed, "405 Method Not Allowed"},
        {ServiceErrorReason::RequestTimeout, "408 Request Timeout"},
        {ServiceErrorReason::Conflict, "409 Conflict"},
        {ServiceErrorReason::UnsupportedMediaType, "415 Unsupported Media Type"},
        {ServiceErrorReason::TooManyRequests, "429 Too Many Requests"},
        {ServiceErrorReason::InternalServerError, "500 Internal Server Error"},
        {ServiceErrorReason::NotImplemented, "501 Not Implemented"},
        {ServiceErrorReason::BadGateway, "502 Bad Gateway"},
        {ServiceErrorReason::ServiceUnavailable, "503 Service Unavailable"},
        {ServiceErrorReason::GatewayTimeout, "504 Gateway Timeout"},
    }};
    for (const auto& [reason, status] : reasons) {
        const std::string_view phrase = status.substr(4);
        CHECK_EQ(std::to_string(proto_packet::status_code(reason)), std::string(status.substr(0, 3)));
        CHECK_EQ(proto_packet::reason_phrase(reason), phrase);
        CHECK_EQ(proto_packet::to_string(reason), std::string(status));
        CHECK(proto_packet::reason_from_status_code(proto_packet::status_code(reason)) == reason);

        // a message says more than the reason
        CHECK_EQ(proto_packet::to_string(ServiceError(reason)), std::string(status));
        const ServiceError error(reason, "why");
        CHECK_EQ(proto_packet::to_string(error), std::string(status) + ": why");
        const HttpResponse response = proto_packet::http_response(error);
        CHECK_EQ(response.status, proto_packet::status_code(reason));
        CHECK_EQ(response.content_type, std::string_view("text/plain; charset=utf-8"));
        CHECK_EQ(text_of(response.body), std::string(phrase) + ": why");
    }

    // a status that isn't a reason
    for (const std::uint16_t status : std::array<std::uint16_t, 3>{0, 200, 418}) {
        CHECK(!proto_packet::reason_from_status_code(status).has_value());
    }
}

/// A call fails with a service error, and an error of the call itself goes through as it is.
TEST(service_errors) {
    TestGreeter greeter;
    const GreeterService service(greeter);

    // a call the service doesn't have
    CHECK_EQ(reason_of(handle_binary(service, "missing", {})), ServiceErrorReason::NotFound);

    // a request that isn't valid for the call, with the reason it isn't as the message
    const ServiceResult<Bytes> invalid = handle_binary(service, "step", {1, 2, 3});
    CHECK(invalid.error() == ServiceError(ServiceErrorReason::BadRequest, "too short"));
    CHECK_EQ(reason_of(handle_binary(service, "greet", {0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0xFF})),
             ServiceErrorReason::BadRequest);

    // an error of the call itself
    const ServiceResult<Bytes> unnamed = handle_binary(service, "greet", encoded(GreetRequest()));
    CHECK_EQ(reason_of(unnamed), ServiceErrorReason::BadRequest);
    CHECK(!unnamed.error().message().has_value());

    TestSilent silent;
    CHECK_EQ(reason_of(handle_binary(SilentService(silent), "anything", {})),
             ServiceErrorReason::NotFound);
}

/// A JSON call has its request and its response in JSON.
TEST(service_json_calls) {
    TestGreeter greeter;
    const GreeterService service(greeter);
    const std::array<std::array<std::string_view, 3>, 5> cases = {{
        {"greet", R"({"name":"Ada"})", R"({"greeting":"Hello, Ada!"})"},
        {"step", R"({"x":1,"y":2})", R"({"x":2,"y":3})"},
        {"color", "2", R"("Green")"},
        {"color", "0", "null"},
        // a `u64` is text
        {"sum", "[1,2,3]", R"("6")"},
    }};
    for (const auto& [call, request, response] : cases) {
        CHECK_EQ(text_of(value_of(handle_json(service, call, request))), std::string(response));
    }

    // a request that isn't a value of the type
    CHECK_EQ(reason_of(handle_json(service, "step", R"({"x":1})")), ServiceErrorReason::BadRequest);
    CHECK_EQ(reason_of(handle_json(service, "sum", "{")), ServiceErrorReason::BadRequest);
}

/// A format has a name and a media type, and binary is the default.
TEST(service_formats) {
    CHECK(Format{} == Format::Binary);
    for (const Format format : {Format::Binary, Format::Json}) {
        CHECK(proto_packet::format_from_name(proto_packet::name(format)) == format);
        CHECK(proto_packet::format_from_media_type(proto_packet::media_type(format)) == format);
    }
    CHECK(!proto_packet::format_from_name("yml").has_value());
    CHECK(proto_packet::format_from_media_type("Application/JSON; charset=utf-8") == Format::Json);
    CHECK(!proto_packet::format_from_media_type("text/plain").has_value());
}

/// A call named like a keyword or a function of the dispatcher has a function of its own.
TEST(service_calls_named_like_keywords) {
    TestNames names;
    const NamesService names_service(names);
    const std::array<std::pair<std::string_view, std::uint8_t>, 4> names_cases = {{
        {"type", 2},
        {"self", 3},
        {"handle", 4},
        {"new", 5},
    }};
    for (const auto& [call, response] : names_cases) {
        CHECK_EQ(value_of(handle_binary(names_service, call, {1, 0, 0, 0})),
                 (Bytes{response, 0, 0, 0}));
    }

    TestMembers members;
    const MembersService members_service(members);
    const std::array<std::pair<std::string_view, std::uint8_t>, 6> members_cases = {{
        {"delete", 2},
        {"assert", 3},
        {"name", 4},
        {"calls", 5},
        {"service", 6},
        {"transport", 8},
    }};
    for (const auto& [call, response] : members_cases) {
        CHECK_EQ(value_of(handle_binary(members_service, call, {1, 0, 0, 0})),
                 (Bytes{response, 0, 0, 0}));
    }

    // a call named like the context, of a type named like the type of the context
    const Bytes context =
        value_of(handle_binary(members_service, "context", encoded(Context{.value = 1})));
    CHECK(*proto_packet::decode<Context>(context) == (Context{.value = 7}));
}

/// A service renamed in C++ has the name of its schema type, and its calls have their schema names.
TEST(service_renamed) {
    TestFinder finder;
    const FinderService service(finder);
    CHECK_EQ(service.name(), std::string_view("names.Lookup"));
    CHECK(std::ranges::equal(service.calls(), std::array<std::string_view, 1>{"get"}));
    CHECK_EQ(value_of(handle_binary(service, "get", {3, 0, 0, 0})), (Bytes{6, 0, 0, 0}));
    CHECK_EQ(reason_of(handle_binary(service, "find", {3, 0, 0, 0})), ServiceErrorReason::NotFound);
}

/// Checks each vector of the shared test vectors of the services, which every language passes.
TEST(service_vectors) {
    TestGreeter greeter;
    TestNames names;
    TestSilent silent;
    const GreeterService greeter_service(greeter);
    const NamesService names_service(names);
    const SilentService silent_service(silent);
    const std::array<const proto_packet::Service<>*, 3> services = {
        &greeter_service,
        &names_service,
        &silent_service,
    };
    std::ifstream file(PROTO_PACKET_SERVICE_VECTORS);
    CHECK(file.is_open());
    std::string line;
    int count = 0;
    std::string failures;
    while (std::getline(file, line)) {
        const ServiceVector vector = read_service_vector(line);
        const auto index = static_cast<std::size_t>(
            std::ranges::find(services, std::string_view(vector.service),
                              &proto_packet::Service<>::name) -
            services.begin());
        if (index >= services.size()) {
            failures += "\n  no test service " + vector.service;
            continue;
        }
        const Format format = proto_packet::format_from_name(vector.format).value_or(Format::Binary);
        const ServiceResult<Bytes> found =
            services.at(index)->handle({}, vector.call, format, vector_bytes(format, vector.request));
        try {
            if (vector.response) {
                CHECK_EQ(value_of(found), vector_bytes(format, *vector.response));
            } else {
                CHECK_EQ(proto_packet::status_code(reason_of(found)), vector.status);
            }
        } catch (const test::Failure& failure) {
            failures += "\n  " + line + "\n    " + failure.message;
        }
        ++count;
    }
    if (!failures.empty()) {
        test::fail(__FILE__, __LINE__, "failed vectors:" + failures);
    }
    CHECK(count > 0);
}

/// A call is a `POST` of its request to its path, and an error is its status with its text.
TEST(service_routes) {
    TestGreeter greeter;
    const GreeterService service(greeter);
    const std::string_view path = "/services.Greeter/step";

    const HttpResponse response = post(service, path, {}, {}, encoded(NestedPoint{.x = 5, .y = 6}));
    CHECK_EQ(response.status, 200);
    CHECK(*proto_packet::decode<NestedPoint>(response.body) == (NestedPoint{.x = 6, .y = 7}));

    // an error is its status, with its reason phrase and its message as the body
    const HttpResponse invalid = post(service, path, {}, {}, {1});
    CHECK_EQ(invalid.status, 400);
    CHECK_EQ(text_of(invalid.body), std::string("Bad Request: too short"));

    // a path that isn't a call
    for (const std::string_view other : {"/services.Greeter/missing", "/services.Greeter/farewell",
                                         "/services.Greeter/", "/services.Greeter",
                                         "/services.Names/step", "services.Greeter/step"}) {
        CHECK_EQ(post(service, other, {}, {}, {}).status, 404);
    }

    // another method of the path of a call
    for (const std::string_view method : {"GET", "PUT", "post"}) {
        const HttpResponse found = send(service, method, path, {}, {}, encoded(NestedPoint{}));
        CHECK_EQ(found.status, 405);
        CHECK_EQ(text_of(found.body), std::string("Method Not Allowed"));
    }

    // an exception that isn't a service error is a 500 without its message, and goes through the
    // call
    ThrowingGreeter throwing;
    const GreeterService broken(throwing);
    const HttpResponse error = post(broken, path, {}, {}, encoded(NestedPoint{}));
    CHECK_EQ(error.status, 500);
    CHECK_EQ(text_of(error.body), std::string("Internal Server Error"));
    bool is_thrown = false;
    try {
        static_cast<void>(broken.handle({}, "step", Format::Binary, encoded(NestedPoint{})));
    } catch (const std::runtime_error&) {
        is_thrown = true;
    }
    CHECK(is_thrown);
}

/// The format of a call is its `fmt` parameter, or its `Content-Type`, and is binary without
/// either.
TEST(service_route_formats) {
    TestGreeter greeter;
    const GreeterService service(greeter);
    const std::string_view path = "/services.Greeter/step";
    const Bytes point = encoded(NestedPoint{.x = 5, .y = 6});
    const Bytes stepped = {6, 0, 0, 0, 7, 0, 0, 0};
    const Bytes json = bytes_of(R"({"x":5,"y":6})");
    const Bytes stepped_json = bytes_of(R"({"x":6,"y":7})");

    // the `fmt` query parameter is the format, which is binary without it
    const std::array<std::tuple<std::string_view, const Bytes*, std::string_view, const Bytes*>, 4>
        queries = {{
            {"", &point, "application/octet-stream", &stepped},
            {"fmt=binary", &point, "application/octet-stream", &stepped},
            {"fmt=json", &json, "application/json", &stepped_json},
            {"a=b&fmt=json", &json, "application/json", &stepped_json},
        }};
    for (const auto& [query, request, content_type, response] : queries) {
        const HttpResponse found = post(service, path, query, {}, *request);
        CHECK_EQ(found.status, 200);
        CHECK_EQ(found.content_type, content_type);
        CHECK_EQ(found.body, *response);
    }

    // a format that isn't supported
    for (const std::string_view query : {"fmt=yml", "fmt="}) {
        const HttpResponse found = post(service, path, query, {}, json);
        CHECK_EQ(found.status, 415);
        CHECK_EQ(text_of(found.body), std::string("Unsupported Media Type"));
    }

    // the content type is the format without the `fmt` parameter, which is used first
    // its parameters are ignored, even with a byte that isn't ASCII
    const std::array<std::tuple<std::string_view, std::string_view, const Bytes*, int>, 7> types = {{
        {"", "application/json", &json, 200},
        {"", "application/octet-stream", &point, 200},
        {"fmt=binary", "application/json", &point, 200},
        {"", "text/plain", &json, 415},
        {"", "Application/JSON ; charset=utf-8", &json, 200},
        {"", "application/json; title=\xFF", &json, 200},
        {"", "application/json\xFF", &json, 415},
    }};
    for (const auto& [query, content_type, request, status] : types) {
        CHECK_EQ(post(service, path, query, content_type, *request).status, status);
    }

    // a JSON request that isn't valid
    CHECK_EQ(post(service, path, "fmt=json", {}, point).status, 400);
}

/// A call is authorized before it is handled, and its authorizer gets the context of the call.
TEST(service_route_authorization) {
    AddingNames names;
    const NamesService service(names);
    const Bytes one = {1, 0, 0, 0};

    // the context of a call is from its authorizer, which gets the call
    const std::array<std::tuple<std::string_view, std::optional<std::string_view>, int, Bytes>, 6>
        cases = {{
            {"type", "10", 200, {11, 0, 0, 0}},
            {"new", "100", 200, {101, 0, 0, 0}},
            {"type", std::nullopt, 401, bytes_of("Unauthorized")},
            {"type", "ten", 401, bytes_of("Unauthorized")},
            {"new", "10", 403, bytes_of("Forbidden")},
            {"missing", "10", 404, bytes_of("Not Found")},
        }};
    for (const auto& [call, key, status, body] : cases) {
        const std::string path = "/services.Names/" + std::string(call);
        const HttpResponse found = post_with_key(service, path, {}, key, one);
        CHECK_EQ(found.status, status);
        CHECK_EQ(found.body, body);
    }

    // a call is authorized before its format is checked and its request is read
    const std::string_view path = "/services.Names/type";
    for (const std::string_view query : {"", "fmt=yml"}) {
        CHECK_EQ(post_with_key(service, path, query, std::nullopt, {1}).status, 401);
    }
    CHECK_EQ(post_with_key(service, path, {}, "10", {1}).status, 400);
}

/// A client makes its calls through a transport, and a local transport calls a service in this
/// process.
TEST(clients) {
    TestGreeter greeter;
    const GreeterService greeter_service(greeter);
    const LocalTransport greeter_transport(greeter_service, std::monostate());
    const GreeterClient client(greeter_transport);

    GreetRequest request;
    request.name = "Ada";
    CHECK(value_of(client.greet(request)).greeting == "Hello, Ada!");
    CHECK(value_of(client.step(NestedPoint{.x = 1, .y = 2})) == (NestedPoint{.x = 2, .y = 3}));
    CHECK(value_of(client.color(2)) == std::optional<Color>(Color::Green));
    CHECK(!value_of(client.color(0)).has_value());
    CHECK_EQ(value_of(client.sum({1, 2, 3})), std::uint64_t{6});

    // an error of the call
    CHECK_EQ(reason_of(client.greet(GreetRequest())), ServiceErrorReason::BadRequest);

    // the calls of a client are named like the functions of the abstract class
    TestNames names;
    const NamesService names_service(names);
    const LocalTransport names_transport(names_service, std::monostate());
    const NamesClient names_client(names_transport);
    CHECK_EQ(value_of(names_client.type(1)), 2U);
    CHECK_EQ(value_of(names_client.self(1)), 3U);
    CHECK_EQ(value_of(names_client.handle(1)), 4U);
    CHECK_EQ(value_of(names_client.new_(1)), 5U);

    // a call named like the transport of the client
    TestMembers members;
    const MembersService members_service(members);
    const LocalTransport members_transport(members_service, std::monostate());
    const MembersClient members_client(members_transport);
    CHECK_EQ(value_of(members_client.delete_(1)), 2U);
    CHECK_EQ(value_of(members_client.service(1)), 6U);
    CHECK(value_of(members_client.context(Context{.value = 1})) == (Context{.value = 7}));
    CHECK_EQ(value_of(members_client.transport(1)), 8U);
}

/// The client of a sub-service refers to the transport of its client.
TEST(sub_service_clients) {
    TestItems items;
    const ItemsService items_service(items);
    const LocalTransport items_transport(items_service, std::monostate());
    const ShopClient shop(items_transport);
    CHECK_EQ(value_of(shop.items().price(3)), std::uint64_t{300});
    CHECK_EQ(value_of(shop.carts().items().price(4)), std::uint64_t{400});
    CHECK_EQ(reason_of(shop.carts().count(5)), ServiceErrorReason::NotFound);

    // a service with calls and a sub-service
    TestCarts carts;
    const CartsService carts_service(carts);
    const LocalTransport carts_transport(carts_service, std::monostate());
    CHECK_EQ(value_of(ShopClient(carts_transport).carts().count(5)), 6U);

    // a sub-service of another schema file
    TestGreeter greeter;
    const GreeterService greeter_service(greeter);
    const LocalTransport greeter_transport(greeter_service, std::monostate());
    CHECK_EQ(value_of(ShopClient(greeter_transport).greeter().sum({1, 2, 3})), std::uint64_t{6});

    // sub-services named like the members of a client and like keywords
    const SubNamesClient names(items_transport);
    CHECK_EQ(value_of(names.transport().price(1)), std::uint64_t{100});
    CHECK_EQ(value_of(names.new_().price(2)), std::uint64_t{200});
    CHECK_EQ(value_of(names.type().price(3)), std::uint64_t{300});
    CHECK_EQ(value_of(names.self().price(4)), std::uint64_t{400});
    CHECK_EQ(value_of(names.property().price(5)), std::uint64_t{500});
    CHECK_EQ(value_of(names.goods().price(6)), std::uint64_t{600});
}

/// A client makes its calls in the format of its transport.
TEST(json_clients) {
    TestGreeter greeter;
    const GreeterService service(greeter);
    const LocalTransport transport(service, std::monostate(), Format::Json);
    CHECK(transport.format() == Format::Json);
    const GreeterClient client(transport);

    // a call is in the format of the transport
    GreetRequest request;
    request.name = "Ada";
    CHECK(value_of(client.greet(request)).greeting == "Hello, Ada!");
    CHECK(value_of(client.step(NestedPoint{.x = 1, .y = 2})) == (NestedPoint{.x = 2, .y = 3}));
    CHECK(value_of(client.color(2)) == std::optional<Color>(Color::Green));
    CHECK_EQ(value_of(client.sum({1, 2, 3})), std::uint64_t{6});
    CHECK_EQ(reason_of(client.greet(GreetRequest())), ServiceErrorReason::BadRequest);

    // a response that isn't JSON of the type
    const FixedTransport fixed(Format::Json, bytes_of(R"({"x":1})"));
    const ClientResult<NestedPoint> found = GreeterClient(fixed).step(NestedPoint{.x = 1, .y = 2});
    CHECK(!found.has_value());
    CHECK(found.error().kind() == ClientErrorKind::InvalidResponse);
}

/// A call of a client fails with the error of its transport, its service or its response.
TEST(client_errors) {
    // a local transport gives every call the same context
    AddingNames names;
    const NamesService service(names);
    const LocalTransport transport(service, std::uint32_t{10});
    CHECK_EQ(value_of(NamesClient(transport).type(1)), 11U);

    // a local transport only has its own service
    CHECK_EQ(reason_of(transport.call("services.Greeter", "type", Bytes{1, 0, 0, 0})),
             ServiceErrorReason::NotFound);
    CHECK_EQ(reason_of(transport.call("services.Names", "missing", {})),
             ServiceErrorReason::NotFound);

    // a response that isn't a value of the type
    const FixedTransport fixed(Format::Binary, {1, 2, 3});
    const ClientResult<NestedPoint> found = GreeterClient(fixed).step(NestedPoint{.x = 1, .y = 2});
    CHECK(!found.has_value());
    CHECK(found.error() == ClientError::invalid_response(proto_packet::Error::TooShort));
    CHECK_EQ(proto_packet::to_string(found.error()), std::string("invalid response: too short"));

    // the text of an error of the transport or the service
    const ClientError refused = ClientError::transport("connection refused");
    CHECK(refused.kind() == ClientErrorKind::Transport);
    CHECK_EQ(proto_packet::to_string(refused), std::string("transport error: connection refused"));
    const ClientError forbidden = ServiceError(ServiceErrorReason::Forbidden, "no key");
    CHECK(forbidden.kind() == ClientErrorKind::Service);
    CHECK_EQ(proto_packet::to_string(forbidden), std::string("403 Forbidden: no key"));
}

/// A client over HTTP posts each call to a server, and gets its response or its error.
TEST(http_clients) {
    TestGreeter greeter;
    const GreeterService greeter_service(greeter);
    AddingNames names;
    const NamesService names_service(names);
    const test::Server server([&](httplib::Server& http) {
        // a route before a service is matched first, and answers with a status that isn't a reason
        http.Post("/services.Greeter/teapot",
                  [](const httplib::Request&, httplib::Response& response) {
                      response.status = 418;
                  });
        proto_packet::serve(http, greeter_service);
        proto_packet::serve(http, names_service, authorize_number_key);
    });
    CHECK_EQ(curl_global_init(CURL_GLOBAL_DEFAULT), CURLE_OK);

    // a call goes to the server in the format of the transport, and its headers go with it
    const HttpTransport transport(server.url() + "/");
    const GreeterClient client(transport);
    CHECK(value_of(client.step(NestedPoint{.x = 1, .y = 2})) == (NestedPoint{.x = 2, .y = 3}));
    CHECK_EQ(value_of(client.sum({1, 2, 3})), std::uint64_t{6});
    const HttpTransport json = transport.with_format(Format::Json);
    CHECK(json.format() == Format::Json);
    GreetRequest request;
    request.name = "Ada";
    CHECK(value_of(GreeterClient(json).greet(request)).greeting == "Hello, Ada!");
    const HttpTransport keyed = transport.with_header("Authorization", "10");
    const NamesClient names_client(keyed);
    CHECK_EQ(value_of(names_client.type(1)), 11U);
    CHECK_EQ(value_of(names_client.self(1)), 11U);

    // an error is the reason of its status, with its message from the body
    CHECK_EQ(reason_of(names_client.new_(1)), ServiceErrorReason::Forbidden);
    CHECK_EQ(reason_of(NamesClient(transport).type(1)), ServiceErrorReason::Unauthorized);
    const ClientResult<Bytes> short_point = transport.call("services.Greeter", "step", Bytes{1});
    CHECK_EQ(reason_of(short_point), ServiceErrorReason::BadRequest);
    CHECK(short_point.error() == ServiceError(ServiceErrorReason::BadRequest, "too short"));
    CHECK_EQ(reason_of(transport.call("services.Greeter", "missing", {})),
             ServiceErrorReason::NotFound);

    // a status that isn't a reason, and a server that isn't there
    const ClientResult<Bytes> teapot = transport.call("services.Greeter", "teapot", {});
    CHECK(!teapot.has_value());
    CHECK(teapot.error() == ClientError::transport("unexpected status: 418"));
    const ClientResult<NestedPoint> closed =
        GreeterClient(HttpTransport("http://127.0.0.1:1")).step(NestedPoint{.x = 1, .y = 2});
    CHECK(!closed.has_value());
    CHECK(closed.error().kind() == ClientErrorKind::Transport);
    CHECK(!closed.error().message().empty());

    // the setup of a transport sets more options of each call
    int setups = 0;
    const HttpTransport timed = transport.with_setup([&](CURL* handle) {
        ++setups;
        CHECK_EQ(curl_easy_setopt(handle, CURLOPT_TIMEOUT_MS, 5000L), CURLE_OK);
    });
    CHECK_EQ(value_of(GreeterClient(timed).sum({1})), std::uint64_t{1});
    CHECK_EQ(value_of(GreeterClient(timed).sum({2})), std::uint64_t{2});
    CHECK_EQ(setups, 2);
    curl_global_cleanup();
}

/// A server serves its services through `handle_http`, with the method, the query and the headers
/// of a call.
TEST(http_servers) {
    TestGreeter greeter;
    const GreeterService greeter_service(greeter);
    TestFinder finder;
    const FinderService finder_service(finder);
    ThrowingGreeter throwing;
    const GreeterService throwing_service(throwing);
    const test::Server server([&](httplib::Server& http) {
        proto_packet::serve(http, greeter_service);
        proto_packet::serve(http, finder_service);
    });
    const test::Server throwing_server([&](httplib::Server& http) {
        proto_packet::serve(http, throwing_service);
    });
    CHECK_EQ(curl_global_init(CURL_GLOBAL_DEFAULT), CURLE_OK);

    // a server serves many services, each under its own name
    const HttpTransport transport(server.url());
    const NestedPoint stepped = value_of(GreeterClient(transport).step(NestedPoint{.x = 1, .y = 2}));
    CHECK(stepped == (NestedPoint{.x = 2, .y = 3}));
    CHECK_EQ(value_of(transport.call("names.Lookup", "get", Bytes{3, 0, 0, 0})),
             (Bytes{6, 0, 0, 0}));
    CHECK(value_of(GreeterClient(transport.with_format(Format::Json)).color(2)) ==
          std::optional<Color>(Color::Green));

    // the `fmt` parameter is the format before the `Content-Type`, and is the format of the
    // response
    httplib::Client client(server.url());
    const std::string point = R"({"x":1,"y":2})";
    const httplib::Result json =
        client.Post("/services.Greeter/step?a=b&fmt=json", point, "text/plain");
    CHECK(json);
    CHECK_EQ(json->status, 200);
    CHECK_EQ(json->body, std::string(R"({"x":2,"y":3})"));
    CHECK_EQ(json->get_header_value("Content-Type"), std::string("application/json"));
    const httplib::Result unsupported = client.Post("/services.Greeter/step", point, "text/plain");
    CHECK(unsupported);
    CHECK_EQ(unsupported->status, 415);
    CHECK_EQ(unsupported->body, std::string("Unsupported Media Type"));

    // another method of a call, and a path under a service that isn't a call, go through the
    // service
    const httplib::Result get = client.Get("/services.Greeter/step");
    CHECK(get);
    CHECK_EQ(get->status, 405);
    CHECK_EQ(get->get_header_value("Allow"), std::string("POST"));
    CHECK_EQ(get->body, std::string("Method Not Allowed"));
    const HttpTransport put = transport.with_setup([](CURL* handle) {
        CHECK_EQ(curl_easy_setopt(handle, CURLOPT_CUSTOMREQUEST, "PUT"), CURLE_OK);
    });
    CHECK_EQ(reason_of(put.call("services.Greeter", "step", Bytes{})),
             ServiceErrorReason::MethodNotAllowed);
    const ClientResult<Bytes> missing = transport.call("services.Greeter", "missing", {});
    CHECK(missing.error() == ServiceError(ServiceErrorReason::NotFound));

    // a path under no service is the server's own `404`
    const httplib::Result other = client.Post("/services.Other/step", std::string(), "text/plain");
    CHECK(other);
    CHECK_EQ(other->status, 404);

    // an exception of a call is a 500, without its message
    const ClientResult<NestedPoint> broken =
        GreeterClient(HttpTransport(throwing_server.url())).step(NestedPoint{.x = 1, .y = 2});
    CHECK(broken.error() == ServiceError(ServiceErrorReason::InternalServerError));
    curl_global_cleanup();
}

/// The body of a refused call is read and dropped, so the client gets the response.
TEST(http_refused_bodies) {
    AddingNames names;
    const NamesService service(names);
    const test::Server server([&](httplib::Server& http) {
        proto_packet::serve(http, service, authorize_number_key);
    });
    httplib::Client client(server.url());
    const std::string half(300'000, '\0');
    const httplib::ContentProvider body = [&](std::size_t, std::size_t, httplib::DataSink& sink) {
        // the server has the time to refuse the call before each half
        std::this_thread::sleep_for(std::chrono::milliseconds(50));
        return sink.write(half.data(), half.size());
    };
    const httplib::Result refused =
        client.Post("/services.Names/type", 2 * half.size(), body, "application/octet-stream");
    CHECK(refused);
    CHECK_EQ(refused->status, 401);
    CHECK_EQ(refused->body, std::string("Unauthorized"));
}

namespace {

/// A greeter that returns an unencodable UTF-8 string to test 500 error scrubbing.
class BadResponseGreeter final : public TestGreeter {
public:
    ServiceResult<GreetResponse> greet(const std::monostate&, GreetRequest) override {
        GreetResponse response;
        response.greeting = std::string("\xFF");
        return response;
    }
};

} // namespace

/// Hardening tests for HTTP transport validation, limits, redirects, and server pre-checks.
TEST(http_hardening) {
    AddingNames names;
    const NamesService names_service(names);
    BadResponseGreeter bad_greeter;
    const GreeterService bad_service(bad_greeter);
    constexpr std::size_t body_limit = 16;
    const test::Server server([&](httplib::Server& http) {
        proto_packet::serve(http, names_service, authorize_number_key, body_limit);
        proto_packet::serve(http, bad_service);
        http.Post("/probe/redirect", [](const httplib::Request&, httplib::Response& response) {
            response.status = 302;
            response.set_header("Location", "/probe/big");
        });
        http.Post("/probe/plain", [](const httplib::Request&, httplib::Response& response) {
            response.status = 400;
            response.set_content("custom reason", "text/plain; charset=utf-8");
        });
        http.Post("/probe/bare", [](const httplib::Request&, httplib::Response& response) {
            response.status = 400;
            response.set_content("Bad Request", "text/plain; charset=utf-8");
        });
        http.Post("/probe/invalid_utf8", [](const httplib::Request&, httplib::Response& response) {
            response.status = 400;
            response.set_content(std::string("\xFF\xFE"), "application/octet-stream");
        });
        http.Post("/probe/big", [](const httplib::Request&, httplib::Response& response) {
            response.status = 200;
            response.set_content(std::string(64, 'a'), "application/octet-stream");
        });
        http.Post("/probe/ct", [](const httplib::Request& request, httplib::Response& response) {
            response.status = 200;
            response.set_content(request.get_header_value("Content-Type"), "text/plain");
        });
    });
    CHECK_EQ(curl_global_init(CURL_GLOBAL_DEFAULT), CURLE_OK);

    // 500 response encode failure does not leak internal codec error message
    const HttpTransport base(server.url());
    GreetRequest greet_req;
    greet_req.name = "Ada";
    const ClientResult<GreetResponse> bad_resp = GreeterClient(base).greet(greet_req);
    CHECK(!bad_resp.has_value());
    CHECK(bad_resp.error() == ServiceError(ServiceErrorReason::InternalServerError));

    // invalid base URLs and segments are rejected
    for (const std::string_view bad_url :
         {"file:///etc/passwd", "http://127.0.0.1:80?q=1", "http://127.0.0.1:80#f", "http://"}) {
        const ClientResult<Bytes> result =
            HttpTransport(std::string(bad_url)).call("probe", "big", {});
        CHECK(!result.has_value());
        CHECK(result.error().kind() == ClientErrorKind::Transport);
    }
    for (const std::string_view segment : {"", ".", "..", "a/b", "a?b", "a#b", "a%20b", "a\nb"}) {
        const ClientResult<Bytes> bad_service_name = base.call(segment, "big", {});
        CHECK(!bad_service_name.has_value());
        CHECK(bad_service_name.error().kind() == ClientErrorKind::Transport);
        const ClientResult<Bytes> bad_call_name = base.call("probe", segment, {});
        CHECK(!bad_call_name.has_value());
        CHECK(bad_call_name.error().kind() == ClientErrorKind::Transport);
    }

    // CRLF header injection is rejected
    CHECK(base.with_header("X-Bad\r\nEvil", "1").call("probe", "big", {}).error().kind() ==
          ClientErrorKind::Transport);
    CHECK(base.with_header("X-Good", "ok\r\nEvil: 1").call("probe", "big", {}).error().kind() ==
          ClientErrorKind::Transport);

    // redirects are not followed
    const ClientResult<Bytes> redirect = base.call("probe", "redirect", {});
    CHECK(!redirect.has_value());
    CHECK(redirect.error() == ClientError::transport("unexpected status: 302"));

    // response size limit is enforced
    const ClientResult<Bytes> too_big = base.with_max_response_bytes(16).call("probe", "big", {});
    CHECK(!too_big.has_value());
    CHECK(too_big.error() == ClientError::transport("response exceeds size limit"));

    // non-200 error bodies are preserved when valid UTF-8 and omitted when bare or invalid UTF-8
    CHECK(base.call("probe", "plain", {}).error() ==
          ServiceError(ServiceErrorReason::BadRequest, "custom reason"));
    CHECK(base.call("probe", "bare", {}).error() == ServiceError(ServiceErrorReason::BadRequest));
    CHECK(base.call("probe", "invalid_utf8", {}).error() ==
          ServiceError(ServiceErrorReason::BadRequest));

    // user Content-Type header cannot override transport format Content-Type
    const ClientResult<Bytes> echoed =
        base.with_format(Format::Json).with_header("content-type", "text/plain").call("probe", "ct", {});
    CHECK_EQ(text_of(value_of(echoed)), std::string("application/json"));

    // server checks auth and format before body limit returns 413
    const Bytes oversized(body_limit + 1, 0);
    CHECK_EQ(reason_of(base.call("services.Names", "type", oversized)),
             ServiceErrorReason::Unauthorized);
    const HttpTransport keyed = base.with_header("Authorization", "10");
    const ClientResult<Bytes> too_large = keyed.call("services.Names", "type", oversized);
    CHECK(!too_large.has_value());
    CHECK(too_large.error() == ClientError::transport("unexpected status: 413"));
    httplib::Client http_client(server.url());
    const httplib::Result bad_fmt =
        http_client.Post("/services.Names/type", httplib::Headers{{"Authorization", "10"}},
                         std::string(body_limit + 1, 'x'), "text/plain");
    CHECK(bad_fmt);
    CHECK_EQ(bad_fmt->status, 415);
    const httplib::Result put_oversized =
        http_client.Put("/services.Names/type", httplib::Headers{{"Authorization", "10"}},
                        std::string(body_limit + 1, 'x'), "application/octet-stream");
    CHECK(put_oversized);
    CHECK_EQ(put_oversized->status, 405);
    CHECK_EQ(put_oversized->get_header_value("Allow"), std::string("POST"));

    curl_global_cleanup();
}
