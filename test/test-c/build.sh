#!/usr/bin/env bash
set -euo pipefail

# Folders
C_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TEST_DIR="$(cd "$C_DIR/.." && pwd)"
ROOT_DIR="$(cd "$TEST_DIR/.." && pwd)"
DEP_C_DIR="$ROOT_DIR/dep/dep-c"
FUZZ_DIR="$TEST_DIR/fuzz-c"

# Tools: each one can be set, & is found on the path otherwise
PACKET="${PACKET:-$ROOT_DIR/compile/target/debug/packet}"
CC="${CC:-cc}"
CXX="${CXX:-c++}"
CMAKE="${CMAKE:-cmake}"
CLANG_FORMAT="${CLANG_FORMAT:-clang-format}"
CLANG_TIDY="${CLANG_TIDY:-clang-tidy}"
BUILD_DIR="${BUILD_DIR:-$C_DIR/build/$(basename "$CC")}"
FUZZ_BUILD_DIR="${FUZZ_BUILD_DIR:-$FUZZ_DIR/build/$(basename "$CC")}"

# Generate: the test schema with a package, & the schema of the C names without one
"$PACKET" fmt --check "$C_DIR/schema" "$C_DIR/errors"
"$PACKET" compile --lang c --package test "$TEST_DIR/schema" "$C_DIR/gen/test"
"$PACKET" compile --lang c "$C_DIR/schema" "$C_DIR/gen/names"

# Name Errors: each folder is a project whose first schema file has the error code on its first
# line, & fails it when it is compiled to C
for folder in "$C_DIR/errors/"*/; do
    folder="${folder%/}"
    first="$(find "$folder" -name '*.pps' | LC_ALL=C sort | head -n 1)"
    code="$(head -n 1 "$first" | sed -n 's|^// error: ||p')"
    target="$(mktemp -d)"
    if output="$("$PACKET" compile --lang c "$folder" "$target" 2>&1)" ||
        [[ -z "$code" || "$output" != *"error[$code]"* ]]; then
        echo "expected ${code:-an error}: $folder" >&2
        echo "$output" >&2
        exit 1
    fi
    rm -r "$target"
done

# Format: the runtime & the tests are formatted, & the generated code is left as it is
style="file:$DEP_C_DIR/.clang-format"
"$CLANG_FORMAT" --style="$style" -i "$DEP_C_DIR/include/"*.h "$DEP_C_DIR/src/"*.[ch] \
    "$C_DIR/tests/"*.[ch] "$FUZZ_DIR/fuzz_targets/"*.c "$FUZZ_DIR/fuzz_targets/support/"*.[ch]
"$CLANG_FORMAT" --style="$style" --dry-run --Werror "$C_DIR/gen/"*/*.[ch]

# Build: the runtime & the tests, with every warning an error, & with the sanitizers
"$CMAKE" -S "$C_DIR" -B "$BUILD_DIR" -DCMAKE_C_COMPILER="$CC" -DCMAKE_EXPORT_COMPILE_COMMANDS=ON \
    > /dev/null
"$CMAKE" --build "$BUILD_DIR" --parallel

# Build: the fuzz targets, with libFuzzer when the compiler has it, & with a driver otherwise
"$CMAKE" -S "$FUZZ_DIR" -B "$FUZZ_BUILD_DIR" -DCMAKE_C_COMPILER="$CC" \
    -DCMAKE_EXPORT_COMPILE_COMMANDS=ON > /dev/null
"$CMAKE" --build "$FUZZ_BUILD_DIR" --parallel

# Lint: on macOS, clang-tidy finds the C library in the SDK
tidy_args=()
if command -v xcrun > /dev/null; then
    tidy_args+=("--extra-arg=-isysroot$(xcrun --show-sdk-path)")
fi
"$CLANG_TIDY" --quiet -p "$BUILD_DIR" --config-file="$DEP_C_DIR/.clang-tidy" \
    ${tidy_args[@]+"${tidy_args[@]}"} "$DEP_C_DIR/src/"*.c "$C_DIR/gen/"*/*.c "$C_DIR/tests/"*.c
"$CLANG_TIDY" --quiet -p "$FUZZ_BUILD_DIR" --config-file="$DEP_C_DIR/.clang-tidy" \
    ${tidy_args[@]+"${tidy_args[@]}"} "$FUZZ_DIR/fuzz_targets/"*.c \
    "$FUZZ_DIR/fuzz_targets/support/"*.c

# C++: the generated headers compile as C++ too
printf '#include "test.h"\n#include "packet.h"\n' | "$CXX" -std=c++11 -Wall -Wextra -Wpedantic \
    -Werror -fsyntax-only -I "$DEP_C_DIR/include" -I "$C_DIR/gen/test" -I "$C_DIR/gen/names" \
    -x c++ -

# Test
"$BUILD_DIR/test_c"

# Fuzz Targets: each target runs over its seeds once, which needs no fuzzer
seeds="$(mktemp -d)"
"$FUZZ_DIR/seeds.sh" "$seeds"
for file in "$FUZZ_DIR/fuzz_targets/"*.c; do
    target="$(basename "$file" .c)"
    if ! output="$("$FUZZ_BUILD_DIR/$target" -artifact_prefix="$seeds/" \
        "$seeds/$target/"* 2>&1)"; then
        echo "expected the seeds to pass: $target" >&2
        echo "$output" >&2
        exit 1
    fi
done
rm -r "$seeds"
