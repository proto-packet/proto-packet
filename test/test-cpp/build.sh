#!/usr/bin/env bash
set -euo pipefail

# Folders
CPP_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$CPP_DIR/../.." && pwd)"
DEP_DIR="$ROOT_DIR/dep/dep-cpp"
FUZZ_DIR="$ROOT_DIR/test/fuzz-cpp"
BUILD_DIR="$CPP_DIR/build"

# Tools: each can be set in the environment (ex: `CLANG_FORMAT=clang-format-18`)
PACKET="${PACKET:-$ROOT_DIR/compile/target/debug/packet}"
CMAKE="${CMAKE:-cmake}"
CLANG_FORMAT="${CLANG_FORMAT:-clang-format}"
CLANG_TIDY="${CLANG_TIDY:-clang-tidy}"

# Compilers: `clang++` and `g++`, without a `g++` that is Clang (ex: on macOS)
if [[ -z "${COMPILERS:-}" ]]; then
    COMPILERS="clang++"
    if command -v g++ >/dev/null && ! g++ --version | grep -q clang; then
        COMPILERS="$COMPILERS g++"
    fi
fi
read -r -a compilers <<<"$COMPILERS"

# Compile Schema: the shared schema, and the schema of the names of C++ in a package
"$PACKET" compile --lang cpp "$ROOT_DIR/test/schema" "$CPP_DIR/generated/schema"
"$PACKET" compile --lang cpp --package app::model "$CPP_DIR/schema" "$CPP_DIR/generated/cpp"

# Compile Coroutines: the services whose calls are coroutines
"$PACKET" compile --lang cpp --coroutines --package app::coroutines "$CPP_DIR/coroutines" \
    "$CPP_DIR/generated/coroutines"

# Compile Dependencies: each project in its own folder under `generated/dependencies/`
LINKED_DIR="$ROOT_DIR/test/test-dependencies"
for project in core cards game; do
    "$PACKET" compile --lang cpp "$LINKED_DIR/$project/schema" \
        "$CPP_DIR/generated/dependencies/$project"
done

# Schema Errors: each schema file fails with the error code on its first line
# - A `// package: ` line after it is the `--package` of the file.
for file in "$CPP_DIR/errors/"*.pps; do
    code="$(head -n 1 "$file" | sed -n 's|^// error: ||p')"
    package="$(sed -n '2s|^// package: ||p' "$file")"
    options=(--lang cpp)
    if [[ -n "$package" ]]; then
        options+=(--package "$package")
    fi
    if output="$("$PACKET" gen "${options[@]}" "$file" 2>&1)" ||
        [[ -z "$code" || "$output" != *"error[$code]"* ]]; then
        echo "expected $code: $file" >&2
        echo "$output" >&2
        exit 1
    fi
done

# Project Errors: the first schema file of each project has the error code on its first line
for project in "$CPP_DIR/errors/"*/; do
    file="$(find "$project" -name '*.pps' | LC_ALL=C sort | head -n 1)"
    code="$(head -n 1 "$file" | sed -n 's|^// error: ||p')"
    if output="$("$PACKET" check --lang cpp "$project" 2>&1)" ||
        [[ -z "$code" || "$output" != *"error[$code]"* ]]; then
        echo "expected ${code:-an error code}: $project" >&2
        echo "$output" >&2
        exit 1
    fi
done

# Format: the runtime and the tests are formatted, and the style leaves the generated code as it is
"$PACKET" fmt --check "$CPP_DIR/schema" "$CPP_DIR/coroutines" "$CPP_DIR/errors"
find "$DEP_DIR/include" "$CPP_DIR/src" "$FUZZ_DIR/fuzz_targets" \
    \( -name '*.hpp' -o -name '*.cpp' \) -print0 |
    xargs -0 "$CLANG_FORMAT" --style="file:$DEP_DIR/.clang-format" -i
wide="$(mktemp -d)"
"$PACKET" compile --lang cpp "$ROOT_DIR/test/wide" "$wide"
find "$CPP_DIR/generated" "$wide" -name '*.hpp' -print0 |
    xargs -0 "$CLANG_FORMAT" --style="file:$DEP_DIR/.clang-format" --dry-run --Werror
rm -r "$wide"

# Headers: each generated header compiles on its own
# - The runtime's header is precompiled once and included first, so it isn't parsed per header.
# - Clang and GCC both use the `.gch` next to the header given to `-include`.
# - Every declaration header includes the runtime, and one is checked without the precompiled one.
# - That one includes no other generated header, which would include the runtime for it.
check_header=(
    "${compilers[0]}" -std=c++20 -Wall -Wextra -Wpedantic -Werror
    -I"$DEP_DIR/include"
    -I"$CPP_DIR/generated/dependencies/core"
    -I"$CPP_DIR/generated/dependencies/cards"
    -I"$CPP_DIR/generated/dependencies/game"
)
precompiled="$BUILD_DIR/headers/proto_packet.hpp"
mkdir -p "$BUILD_DIR/headers"
echo "#include <proto_packet/proto_packet.hpp>" >"$precompiled"
"${check_header[@]}" -x c++-header "$precompiled" -o "$precompiled.gch"
find "$CPP_DIR/generated" -name '*.hpp' -print0 |
    xargs -0 -P 8 -I {} bash -c 'echo "#include \"$1\"" | "${@:2}" -fsyntax-only -x c++ -' \
        _ {} "${check_header[@]}" -include "$precompiled"
alone="$(grep -rL --include='*.decl.hpp' '#include "' "$CPP_DIR/generated" | LC_ALL=C sort |
    head -n 1)"
echo "#include \"$alone\"" | "${check_header[@]}" -fsyntax-only -x c++ -

# Changed Dependency: compiling fails when a dependency is from another version of its schema
work="$(mktemp -d)"
cp -R "$LINKED_DIR/core/schema" "$work/schema"
sed -i.bak "s|    units: u32;|    units: u64;|" "$work/schema/money.pps"
"$PACKET" compile --lang cpp "$work/schema" "$work/core"
if output="$(echo '#include <test/cards/deck/card.hpp>' | "${compilers[0]}" -std=c++20 \
    -I"$DEP_DIR/include" -I"$work/core" -I"$CPP_DIR/generated/dependencies/cards" \
    -fsyntax-only -x c++ - 2>&1)" ||
    [[ "$output" != *'money.Amount` is from another version of its schema'* ]]; then
    echo "expected changed dependency compile to fail: $work" >&2
    echo "$output" >&2
    exit 1
fi
rm -r "$work"

# Deprecated: code that uses a deprecated type or member is warned, unlike the generated code
# - Each use is an expression after the headers, which fails to compile with `-Werror`.
# - The uses are in `sizeof`, so they aren't evaluated.
deprecated_uses=(
    "::deprecated::OldPoint{}"
    "::deprecated::Sizes{}.old_width"
    "::deprecated::Label{}.old_text"
    "::deprecated::Level::Medium"
    "::deprecated::Amount::Nothing{}"
    "std::declval<::deprecated::SizesRef>().old_width()"
    "std::declval<::deprecated::SizesView>().old_width()"
    "std::declval<::deprecated::LabelBuf>().set_old_text(\"\")"
    "std::declval<::deprecated::AmountRef>().is_nothing()"
    "std::declval<::deprecated::AmountView>().is_nothing()"
    "std::declval<::deprecated::PingerClient>().old_ping(0)"
)
deprecated_headers="$(printf '#include "deprecated/%s.hpp"\n' amount holder label level pinger \
    old_point sizes)"
for use in "${deprecated_uses[@]}"; do
    source="$deprecated_headers"$'\n'"void use() { static_cast<void>(sizeof($use)); }"
    if output="$(echo "$source" | "${check_header[@]}" -I"$CPP_DIR/generated/schema" \
        -fsyntax-only -x c++ - 2>&1)" || [[ "$output" != *"deprecated-declarations"* ]]; then
        echo "expected a warning of a deprecated use: $use" >&2
        echo "$output" >&2
        exit 1
    fi
done
# - The uses of what isn't deprecated have no warning, even when the runtime is given a deprecated type.
echo "$deprecated_headers"$'\n'"void use() {
    static_cast<void>(::deprecated::Sizes{}.width);
    static_cast<void>(proto_packet::encode(::deprecated::Holder{}));
    static_cast<void>(proto_packet::to_json(::deprecated::Amount{}));
    static_cast<void>(proto_packet::decode<::deprecated::Label>({}));
    ::deprecated::Label label;
    static_cast<void>(proto_packet::erase_field(label, 1));
}" | "${check_header[@]}" -I"$CPP_DIR/generated/schema" -fsyntax-only -x c++ -

# Build and Test: with each compiler, under AddressSanitizer and UndefinedBehaviorSanitizer
# - Each fuzz target runs over its seeds, which needs no fuzzer.
seeds="$(mktemp -d)"
"$FUZZ_DIR/seeds.sh" "$seeds"
for compiler in "${compilers[@]}"; do
    build="$BUILD_DIR/${compiler//\//_}"
    "$CMAKE" -S "$CPP_DIR" -B "$build" -DCMAKE_CXX_COMPILER="$compiler" -DCMAKE_BUILD_TYPE=Debug \
        -DCMAKE_EXPORT_COMPILE_COMMANDS=ON >/dev/null
    "$CMAKE" --build "$build" --parallel
    "$build/tests"
    for target in decode json setters; do
        "$build/fuzz_$target" "$seeds/$target/"*
    done
done
rm -r "$seeds"

# Portable: the tests again with the math of `u128` and `i128` that doesn't use `__int128`
portable="$BUILD_DIR/portable"
"$CMAKE" -S "$CPP_DIR" -B "$portable" -DCMAKE_CXX_COMPILER="${compilers[0]}" \
    -DCMAKE_BUILD_TYPE=Debug -DPROTO_PACKET_PORTABLE_INT128=ON >/dev/null
"$CMAKE" --build "$portable" --parallel --target tests
"$portable/tests"

# Lint: the runtime and the generated code in one file of their headers, the tests and the fuzz targets
# - It uses the commands of the Clang build, and a build without Clang isn't linted.
# - The tests include the runtime and the generated code as system headers, so they aren't linted again.
# - On macOS, a clang-tidy that isn't Apple's finds the standard headers in the SDK.
# - The headers find cpp-httplib in the folder CMake found it in, unless it is the system folder.
# - The math of `u128` and `i128` that doesn't use `__int128` is linted on its own.
clang_build=""
for compiler in "${compilers[@]}"; do
    if "$compiler" --version | grep -q clang; then
        clang_build="$BUILD_DIR/${compiler//\//_}"
        break
    fi
done
if [[ -n "$clang_build" ]]; then
    tidy=("$CLANG_TIDY" --quiet --config-file="$DEP_DIR/.clang-tidy")
    if command -v xcrun >/dev/null; then
        tidy+=("--extra-arg=-isysroot$(xcrun --show-sdk-path)")
    fi
    headers="$BUILD_DIR/headers/all.cpp"
    find "$DEP_DIR/include" "$CPP_DIR/generated" -name '*.hpp' | LC_ALL=C sort |
        sed 's|.*|#include "&"|' >"$headers"
    includes=(
        -I"$DEP_DIR/include"
        -I"$CPP_DIR/generated/schema"
        -I"$CPP_DIR/generated/cpp"
        -I"$CPP_DIR/generated/coroutines"
        -I"$CPP_DIR/generated/dependencies/core"
        -I"$CPP_DIR/generated/dependencies/cards"
        -I"$CPP_DIR/generated/dependencies/game"
    )
    while IFS= read -r folder; do
        if [[ -f "$folder/httplib.h" && "$folder" != /usr/include ]]; then
            includes+=("-isystem$folder")
        fi
    done <"$clang_build/httplib-includes.txt"
    "${tidy[@]}" "$headers" -- -std=c++20 "${includes[@]}" &
    lint_headers=$!
    portable_header="$BUILD_DIR/headers/int128.cpp"
    echo "#include \"$DEP_DIR/include/proto_packet/int128.hpp\"" >"$portable_header"
    "${tidy[@]}" "$portable_header" -- -std=c++20 -DPROTO_PACKET_PORTABLE_INT128 &
    lint_portable=$!
    find "$CPP_DIR/src" "$FUZZ_DIR/fuzz_targets" -name '*.cpp' -print0 |
        xargs -0 -P 8 -n 1 "${tidy[@]}" -p "$clang_build" \
            "--extra-arg-before=-isystem$DEP_DIR/include" \
            "--extra-arg-before=-isystem$CPP_DIR/generated/schema" \
            "--extra-arg-before=-isystem$CPP_DIR/generated/cpp" \
            "--extra-arg-before=-isystem$CPP_DIR/generated/coroutines" \
            "--extra-arg-before=-isystem$CPP_DIR/generated/dependencies/core" \
            "--extra-arg-before=-isystem$CPP_DIR/generated/dependencies/cards" \
            "--extra-arg-before=-isystem$CPP_DIR/generated/dependencies/game"
    wait "$lint_headers"
    wait "$lint_portable"
fi

# Install: stage the runtime and verify both CMake find_package and pkg-config
install_dir="$BUILD_DIR/install"
mkdir -p "$install_dir"
"$CMAKE" -S "$DEP_DIR" -B "$install_dir/dep-build" -DCMAKE_CXX_COMPILER="${compilers[0]}" \
    -DCMAKE_INSTALL_PREFIX="$install_dir/prefix" -DPROTO_PACKET_INSTALL=ON >/dev/null
"$CMAKE" --install "$install_dir/dep-build" >/dev/null
cat >"$install_dir/consumer.cpp" <<'EOF'
#include <proto_packet/proto_packet.hpp>

int main() {
    const auto big = proto_packet::BigInt::from_text("-42");
    if (!big || big->to_text() != "-42") {
        return 1;
    }
    const auto half = proto_packet::Float16::from_f64(0.5);
    return half.to_f64() == 0.5 ? 0 : 1;
}
EOF
cat >"$install_dir/CMakeLists.txt" <<'EOF'
cmake_minimum_required(VERSION 3.20)
project(proto_packet_consumer LANGUAGES CXX)
find_package(proto_packet CONFIG REQUIRED)
add_executable(consumer consumer.cpp)
target_link_libraries(consumer PRIVATE proto_packet::proto_packet)
EOF
"$CMAKE" -S "$install_dir" -B "$install_dir/consumer-build" \
    -DCMAKE_CXX_COMPILER="${compilers[0]}" -DCMAKE_PREFIX_PATH="$install_dir/prefix" >/dev/null
"$CMAKE" --build "$install_dir/consumer-build" --parallel >/dev/null
"$install_dir/consumer-build/consumer"
if command -v pkg-config >/dev/null; then
    pc_path="$install_dir/prefix/lib/pkgconfig:$install_dir/prefix/lib64/pkgconfig"
    for dir in "$install_dir/prefix/lib/"*/pkgconfig; do
        if [[ -d "$dir" ]]; then
            pc_path="$dir:$pc_path"
        fi
    done
    PKG_CONFIG_PATH="$pc_path" pkg-config --validate proto-packet-cpp
    # shellcheck disable=SC2046
    "${compilers[0]}" -std=c++20 "$install_dir/consumer.cpp" \
        $(PKG_CONFIG_PATH="$pc_path" pkg-config --cflags proto-packet-cpp) \
        -o "$install_dir/consumer_pc"
    "$install_dir/consumer_pc"
fi
