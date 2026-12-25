#pragma once

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <span>
#include <string>

#include "test.hpp"
#include "vectors.hpp"

/// Checks the `size` bytes at the `data` as an input of the target, and aborts when a check fails.
///
/// # Note
/// - It is what libFuzzer or the driver calls with each input.
extern "C" int LLVMFuzzerTestOneInput(const std::uint8_t* data, std::size_t size);

namespace fuzz {

/// Calls `check(checks)` with the checks of each type, and aborts when it fails.
template <typename F>
void each_type(const F& check) {
    for (const std::span<const test::NamedChecks> part :
         {test::struct_checks(), test::other_struct_checks(), test::message_checks(),
          test::variant_checks()}) {
        for (const auto& [name, checks] : part) {
            try {
                check(checks);
            } catch (const test::Failure& failure) {
                std::fprintf(stderr, "FAILED %s\n  %s\n", std::string(name).c_str(),
                             failure.message.c_str());
                std::abort();
            }
        }
    }
}

} // namespace fuzz
