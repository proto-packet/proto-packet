#!/usr/bin/env bash
set -euo pipefail

# Folders
C_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TEST_DIR="$(cd "$C_DIR/.." && pwd)"
ROOT_DIR="$(cd "$TEST_DIR/.." && pwd)"
DEP_C_DIR="$ROOT_DIR/dep/dep-c"
FUZZ_DIR="$TEST_DIR/fuzz-c"

# Tools: each one can be set, and is found on the path otherwise
PACKET="${PACKET:-$ROOT_DIR/compile/target/debug/packet}"
CC="${CC:-cc}"
CXX="${CXX:-c++}"
CMAKE="${CMAKE:-cmake}"
CLANG_FORMAT="${CLANG_FORMAT:-clang-format}"
CLANG_TIDY="${CLANG_TIDY:-clang-tidy}"
BUILD_DIR="${BUILD_DIR:-$C_DIR/build/$(basename "$CC")}"
FUZZ_BUILD_DIR="${FUZZ_BUILD_DIR:-$FUZZ_DIR/build/$(basename "$CC")}"

# Jobs: the processes that run at once, one for each processor
JOBS="${JOBS:-$(getconf _NPROCESSORS_ONLN)}"

# Generate: the test schema with a package, and the schema of the C names without one
"$PACKET" fmt --check "$C_DIR/schema" "$C_DIR/errors"
"$PACKET" compile --lang c --package test "$TEST_DIR/schema" "$C_DIR/gen/test"
"$PACKET" compile --lang c "$C_DIR/schema" "$C_DIR/gen/names"

# Generate: the projects that depend on each other, each in its own folder
LINKED_DIR="$TEST_DIR/test-dependencies"
for project in core cards game; do
    "$PACKET" compile --lang c "$LINKED_DIR/$project/schema" "$C_DIR/gen/dependencies/$project"
done

# Name Errors: each folder is a project whose first schema file has the error code on its first
# line, and fails it when it is compiled to C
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

# Format: the runtime and the tests are formatted, and the generated code is left as it is
style="file:$DEP_C_DIR/.clang-format"
"$CLANG_FORMAT" --style="$style" -i "$DEP_C_DIR/include/"*.h "$DEP_C_DIR/src/"*.[ch] \
    "$C_DIR/tests/"*.[ch] "$FUZZ_DIR/fuzz_targets/"*.c "$FUZZ_DIR/fuzz_targets/support/"*.[ch]
wide="$(mktemp -d)"
"$PACKET" compile --lang c "$TEST_DIR/wide" "$wide"
"$CLANG_FORMAT" --style="$style" --dry-run --Werror "$C_DIR/gen/"*/*.[ch] \
    "$C_DIR/gen/dependencies/"*/*.[ch] "$wide/"*.[ch]
rm -r "$wide"

# Build: the runtime and the tests, with every warning an error, and with the sanitizers
"$CMAKE" -S "$C_DIR" -B "$BUILD_DIR" -DCMAKE_C_COMPILER="$CC" -DCMAKE_EXPORT_COMPILE_COMMANDS=ON \
    > /dev/null
"$CMAKE" --build "$BUILD_DIR" --parallel "$JOBS"

# Build: the fuzz targets, with libFuzzer when the compiler has it, and with a driver otherwise
"$CMAKE" -S "$FUZZ_DIR" -B "$FUZZ_BUILD_DIR" -DCMAKE_C_COMPILER="$CC" \
    -DCMAKE_EXPORT_COMPILE_COMMANDS=ON > /dev/null
"$CMAKE" --build "$FUZZ_BUILD_DIR" --parallel "$JOBS"

# Lint: with the commands of a Clang build, so a build without Clang isn't linted
# - On macOS, clang-tidy finds the C library in the SDK.
if "$CC" --version | grep -q clang; then
    tidy=("$CLANG_TIDY" --quiet --config-file="$DEP_C_DIR/.clang-tidy")
    if command -v xcrun > /dev/null; then
        tidy+=("--extra-arg=-isysroot$(xcrun --show-sdk-path)")
    fi
    printf '%s\0' "$DEP_C_DIR/src/"*.c "$C_DIR/gen/"*/*.c "$C_DIR/gen/dependencies/"*/*.c \
        "$C_DIR/tests/"*.c | xargs -0 -P "$JOBS" -n 1 "${tidy[@]}" -p "$BUILD_DIR"
    printf '%s\0' "$FUZZ_DIR/fuzz_targets/"*.c "$FUZZ_DIR/fuzz_targets/support/"*.c |
        xargs -0 -P "$JOBS" -n 1 "${tidy[@]}" -p "$FUZZ_BUILD_DIR"
fi

# C++: the generated headers compile as C++ too
printf '#include "test.h"\n#include "packet.h"\n#include "test_game.h"\n' | "$CXX" -std=c++11 \
    -Wall -Wextra -Wpedantic -Werror -fsyntax-only -I "$DEP_C_DIR/include" -I "$C_DIR/gen/test" \
    -I "$C_DIR/gen/names" -I "$C_DIR/gen/dependencies/core" -I "$C_DIR/gen/dependencies/cards" \
    -I "$C_DIR/gen/dependencies/game" -x c++ -

# Changed Dependency: compiling fails when a dependency is from another version of its schema
work="$(mktemp -d)"
cp -R "$LINKED_DIR/core/schema" "$work/schema"
sed -i.bak "s|    units: u32;|    units: u64;|" "$work/schema/money.pps"
"$PACKET" compile --lang c "$work/schema" "$work/core"
if output="$("$CC" -std=c11 -fsyntax-only -I "$DEP_C_DIR/include" -I "$work/core" \
    -I "$C_DIR/gen/dependencies/cards" "$C_DIR/gen/dependencies/cards/test_cards.c" 2>&1)" ||
    [[ "$output" != *'money.Amount` is from another version of its schema'* ]]; then
    echo "expected changed dependency compile to fail: $work" >&2
    echo "$output" >&2
    exit 1
fi
rm -r "$work"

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

# Install: stage the runtime and verify both CMake find_package and pkg-config
install_dir="$(mktemp -d)"
"$CMAKE" -S "$DEP_C_DIR" -B "$install_dir/dep-build" -DCMAKE_C_COMPILER="$CC" \
    -DCMAKE_INSTALL_PREFIX="$install_dir/prefix" > /dev/null
"$CMAKE" --build "$install_dir/dep-build" --parallel "$JOBS" > /dev/null
"$CMAKE" --install "$install_dir/dep-build" > /dev/null
cat > "$install_dir/consumer.c" << 'EOF'
#include "proto_packet.h"
#include "proto_packet_curl.h"
#include "proto_packet_microhttpd.h"

int main(void) {
    pp_arena arena;
    pp_arena_init(&arena);
    pp_arena_free(&arena);
    pp_curl_transport curl = {0};
    (void)pp_curl_transport_get(&curl);
    struct MHD_Daemon *(*volatile start)(
        pp_microhttpd_server *,
        unsigned int,
        uint16_t,
        const struct MHD_OptionItem *
    ) = pp_microhttpd_start;
    if (start == NULL) {
        return 1;
    }
    return pp_error_text(PP_OK) == NULL ? 1 : 0;
}
EOF
cat > "$install_dir/CMakeLists.txt" << 'EOF'
cmake_minimum_required(VERSION 3.16)
project(proto_packet_consumer LANGUAGES C)
find_package(ProtoPacket CONFIG REQUIRED)
add_executable(consumer consumer.c)
target_link_libraries(
    consumer
    PRIVATE
    ProtoPacket::proto_packet
    ProtoPacket::proto_packet_curl
    ProtoPacket::proto_packet_microhttpd
)
EOF
"$CMAKE" -S "$install_dir" -B "$install_dir/consumer-build" -DCMAKE_C_COMPILER="$CC" \
    -DCMAKE_PREFIX_PATH="$install_dir/prefix" > /dev/null
"$CMAKE" --build "$install_dir/consumer-build" --parallel "$JOBS" > /dev/null
"$install_dir/consumer-build/consumer"
if command -v pkg-config > /dev/null; then
    pc_path="$install_dir/prefix/lib/pkgconfig:$install_dir/prefix/lib64/pkgconfig"
    for dir in "$install_dir/prefix/lib/"*/pkgconfig; do
        if [[ -d "$dir" ]]; then
            pc_path="$dir:$pc_path"
        fi
    done
    PKG_CONFIG_PATH="$pc_path" pkg-config --validate proto-packet proto-packet-curl \
        proto-packet-microhttpd
    # shellcheck disable=SC2046
    "$CC" -std=c11 "$install_dir/consumer.c" \
        $(PKG_CONFIG_PATH="$pc_path" pkg-config --cflags --libs proto-packet-curl \
            proto-packet-microhttpd) \
        -o "$install_dir/consumer_pc"
    "$install_dir/consumer_pc"
fi
rm -r "$install_dir"
