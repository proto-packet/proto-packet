#include <cstdio>
#include <exception>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "test.hpp"

namespace test {

namespace {

/// Gets the tests, with their names.
std::vector<std::pair<const char*, Function>>& tests() {
    static std::vector<std::pair<const char*, Function>> tests;
    return tests;
}

} // namespace

Register::Register(const char* name, Function function) {
    tests().emplace_back(name, function);
}

void fail(const char* file, int line, const std::string& message) {
    throw Failure{std::string(file) + ":" + std::to_string(line) + ": " + message};
}

std::vector<std::uint8_t> bytes(std::string_view hex) {
    std::vector<std::uint8_t> result;
    for (std::size_t i = 0; i + 1 < hex.size(); i += 2) {
        result.push_back(
            static_cast<std::uint8_t>(std::stoul(std::string(hex.substr(i, 2)), nullptr, 16)));
    }
    return result;
}

} // namespace test

/// Runs the tests, or the tests whose names contain the first argument.
int main(int argc, char** argv) {
    const std::string_view filter = argc > 1 ? argv[1] : "";
    int passed = 0;
    int failed = 0;
    for (const auto& [name, function] : test::tests()) {
        if (std::string_view(name).find(filter) == std::string_view::npos) {
            continue;
        }
        try {
            function();
            ++passed;
        } catch (const test::Failure& failure) {
            ++failed;
            std::fprintf(stderr, "FAILED %s\n  %s\n", name, failure.message.c_str());
        } catch (const std::exception& exception) {
            ++failed;
            std::fprintf(stderr, "FAILED %s\n  exception: %s\n", name, exception.what());
        }
    }
    std::printf("%d passed, %d failed\n", passed, failed);
    return failed == 0 ? 0 : 1;
}
