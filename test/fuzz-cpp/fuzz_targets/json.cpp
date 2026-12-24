#include <cstddef>
#include <cstdint>
#include <string_view>

#include "fuzz.hpp"

/// Checks any bytes as the JSON of each type of the test schema.
int LLVMFuzzerTestOneInput(const std::uint8_t* data, std::size_t size) {
    const std::string_view text(reinterpret_cast<const char*>(data), size);
    fuzz::each_type([&](const test::Checks& checks) {
        checks.json(text);
    });
    return 0;
}
