#pragma once

#include <cstddef>
#include <cstdint>
#include <sstream>
#include <string>
#include <string_view>
#include <vector>

#include <proto_packet/proto_packet.hpp>

namespace test {

/// A test, which fails by throwing a [Failure].
using Function = void (*)();

/// A failed check of a test.
struct Failure {
    /// What failed, with where.
    std::string message;
};

/// Adds the test with the `name` and the `function`, which runs with the others.
struct Register {
    Register(const char* name, Function function);
};

/// Fails the test, with the `message` and where it failed.
[[noreturn]] void fail(const char* file, int line, const std::string& message);

/// Gets the text of the `value`, for a failed check.
template <typename T>
std::string text(const T& value) {
    std::ostringstream out;
    if constexpr (std::is_same_v<T, proto_packet::Error>) {
        out << proto_packet::message(value);
    } else if constexpr (std::is_same_v<T, std::vector<std::uint8_t>>) {
        out << std::hex;
        for (const std::uint8_t byte : value) {
            out << (byte < 16 ? "0" : "") << static_cast<unsigned>(byte);
        }
    } else if constexpr (std::is_enum_v<T>) {
        out << static_cast<long long>(value);
    } else {
        out << value;
    }
    return out.str();
}

/// Gets the bytes of the `hex` text.
std::vector<std::uint8_t> bytes(std::string_view hex);

/// Gets the bytes of a message with the `fields`, which are in the order of their tag numbers.
std::vector<std::uint8_t> message(const std::vector<proto_packet::FieldRef>& fields);

/// Checks that the `actual` value equals the `expected` value, where `expression` is its text.
template <typename A, typename E>
void check_eq(const A& actual, const E& expected, const char* expression, const char* file,
              int line) {
    if (!(actual == expected)) {
        fail(file, line,
             std::string(expression) + " is " + text(actual) + ", not " + text(expected));
    }
}

/// Checks that the `result` has a value, where `expression` is its text.
template <typename R>
void check_ok(const R& result, const char* expression, const char* file, int line) {
    if (!result.has_value()) {
        fail(file, line, std::string(expression) + " failed: " + text(result.error()));
    }
}

/// Checks that the `result` failed with the `error`, where `expression` is its text.
template <typename R>
void check_error(const R& result, proto_packet::Error error, const char* expression,
                 const char* file, int line) {
    if (result.has_value()) {
        fail(file, line, std::string(expression) + " didn't fail");
    }
    check_eq(result.error(), error, expression, file, line);
}

/// Checks that the `json` of a `T` isn't read when it is cut short.
///
/// # Note
/// - Each cut text is in memory of its exact size, so a read past its end is caught.
template <typename T>
void check_cut_json(std::string_view json) {
    for (std::size_t len = 0; len < json.size(); ++len) {
        const std::string_view part = json.substr(0, len);
        const std::vector<char> cut(part.begin(), part.end());
        if (proto_packet::from_json<T>(std::string_view(cut.data(), cut.size()))) {
            fail(__FILE__, __LINE__, "the cut JSON was read: " + std::string(part));
        }
    }
}

} // namespace test

/// Defines the test with the `name`.
#define TEST(name)                                               \
    static void name();                                          \
    static const test::Register name##_register(#name, &(name)); \
    static void name()

/// Checks that the condition is true.
#define CHECK(...)                                        \
    do {                                                  \
        if (!(__VA_ARGS__)) {                             \
            test::fail(__FILE__, __LINE__, #__VA_ARGS__); \
        }                                                 \
    } while (false)

/// Checks that the `actual` value equals the `expected` value.
#define CHECK_EQ(actual, expected) test::check_eq((actual), (expected), #actual, __FILE__, __LINE__)

/// Checks that the `expression` has a value.
#define CHECK_OK(expression) test::check_ok((expression), #expression, __FILE__, __LINE__)

/// Checks that the `expression` failed with the `code`.
#define CHECK_ERROR(expression, code) \
    test::check_error((expression), (code), #expression, __FILE__, __LINE__)
