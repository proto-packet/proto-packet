#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <span>
#include <vector>

#include "fuzz.hpp"

/// Checks the setters of each type of the test schema with any two encodings of it.
///
/// # Note
/// - The input is the length of the first encoding in two bytes, then both encodings.
int LLVMFuzzerTestOneInput(const std::uint8_t* data, std::size_t size) {
    if (size < 2) {
        return 0;
    }
    const std::span<const std::uint8_t> bytes = std::span(data, size).subspan(2);
    const std::size_t len = std::min<std::size_t>(data[0] * 256U + data[1], bytes.size());
    const std::vector<std::uint8_t> first(bytes.begin(),
                                          bytes.begin() + static_cast<std::ptrdiff_t>(len));
    const std::vector<std::uint8_t> second(bytes.begin() + static_cast<std::ptrdiff_t>(len),
                                           bytes.end());
    fuzz::each_type([&](const test::Checks& checks) {
        if (checks.decodes(first) && checks.decodes(second)) {
            checks.pair(first, second);
        }
    });
    return 0;
}
