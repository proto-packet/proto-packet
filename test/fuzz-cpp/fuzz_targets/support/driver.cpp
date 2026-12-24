#include <cstdint>
#include <cstdio>
#include <exception>
#include <fstream>
#include <iterator>
#include <stdexcept>
#include <vector>

#include "fuzz.hpp"

namespace {

/// Runs the target over the input file at the `path`.
///
/// # Note
/// - The input is in memory of its exact size, so a read past it is caught.
void run_file(const char* path) {
    std::ifstream file(path, std::ios::binary);
    if (!file) {
        throw std::runtime_error("can't read the file");
    }
    const std::vector<char> read{std::istreambuf_iterator<char>(file), {}};
    const std::vector<std::uint8_t> input(read.begin(), read.end());
    LLVMFuzzerTestOneInput(input.data(), input.size());
}

} // namespace

/// Runs the target over each input file of the arguments, for a build without libFuzzer.
///
/// # Note
/// - The arguments that start with `-` are options of libFuzzer, which are skipped.
int main(int argc, char** argv) {
    for (int i = 1; i < argc; ++i) {
        if (argv[i][0] == '-') {
            continue;
        }
        try {
            run_file(argv[i]);
        } catch (const std::exception& exception) {
            std::fprintf(stderr, "%s: %s\n", argv[i], exception.what());
            return 1;
        }
    }
    return 0;
}
