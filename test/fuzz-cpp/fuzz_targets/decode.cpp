#include <cstddef>
#include <cstdint>
#include <vector>

#include "fuzz.hpp"

/// Checks any bytes as an encoding of each type of the test schema.
int LLVMFuzzerTestOneInput(const std::uint8_t* data, std::size_t size) {
    const std::vector<std::uint8_t> bytes(data, data + size);
    fuzz::each_type([&](const test::Checks& checks) {
        checks.bytes(bytes);
    });
    return 0;
}
