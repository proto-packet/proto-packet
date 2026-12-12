#!/usr/bin/env bash
set -euo pipefail

# Folders
CPP_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$CPP_DIR/../.." && pwd)"
DEP_DIR="$ROOT_DIR/dep/dep-cpp"
BUILD_DIR="$CPP_DIR/build"

# Tools: each can be set in the environment (ex: `CLANG_FORMAT=clang-format-18`)
PACKET="${PACKET:-$ROOT_DIR/compile/target/debug/packet}"
CMAKE="${CMAKE:-cmake}"
CLANG_FORMAT="${CLANG_FORMAT:-clang-format}"
CLANG_TIDY="${CLANG_TIDY:-clang-tidy}"

# Compilers: `clang++` & `g++`, without a `g++` that is Clang (ex: on macOS)
if [[ -z "${COMPILERS:-}" ]]; then
    COMPILERS="clang++"
    if command -v g++ >/dev/null && ! g++ --version | grep -q clang; then
        COMPILERS="$COMPILERS g++"
    fi
fi
read -r -a compilers <<<"$COMPILERS"

# Compile Schema: the shared schema, & the schema of the names of C++ in a package
"$PACKET" compile --lang cpp "$ROOT_DIR/test/schema" "$CPP_DIR/generated/schema"
"$PACKET" compile --lang cpp --package app::model "$CPP_DIR/schema" "$CPP_DIR/generated/cpp"

# Schema Errors: each schema file fails with the error code on its first line
for file in "$CPP_DIR/errors/"*.pps; do
    code="$(head -n 1 "$file" | sed -n 's|^// error: ||p')"
    if output="$("$PACKET" gen --lang cpp "$file" 2>&1)" ||
        [[ -z "$code" || "$output" != *"error[$code]"* ]]; then
        echo "expected $code: $file" >&2
        echo "$output" >&2
        exit 1
    fi
done

# Format: the runtime & the tests are formatted, & the style leaves the generated code as it is
"$PACKET" fmt --check "$CPP_DIR/schema" "$CPP_DIR/errors"
find "$DEP_DIR/include" "$CPP_DIR/src" \( -name '*.hpp' -o -name '*.cpp' \) -print0 |
    xargs -0 "$CLANG_FORMAT" --style="file:$DEP_DIR/.clang-format" -i
find "$CPP_DIR/generated" -name '*.hpp' -print0 |
    xargs -0 "$CLANG_FORMAT" --style="file:$DEP_DIR/.clang-format" --dry-run --Werror

# Headers: each generated header compiles on its own
# - The runtime's header is precompiled once & included first, so it isn't parsed per header.
# - Clang & GCC both use the `.gch` next to the header given to `-include`.
# - Every declaration header includes the runtime, & one is checked without the precompiled one.
# - That one includes no other generated header, which would include the runtime for it.
check_header=("${compilers[0]}" -std=c++20 -Wall -Wextra -Wpedantic -Werror -I"$DEP_DIR/include")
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

# Build & Test: with each compiler, under AddressSanitizer & UndefinedBehaviorSanitizer
for compiler in "${compilers[@]}"; do
    build="$BUILD_DIR/${compiler//\//_}"
    "$CMAKE" -S "$CPP_DIR" -B "$build" -DCMAKE_CXX_COMPILER="$compiler" -DCMAKE_BUILD_TYPE=Debug \
        -DCMAKE_EXPORT_COMPILE_COMMANDS=ON >/dev/null
    "$CMAKE" --build "$build" --parallel
    "$build/tests"
done

# Lint: the runtime & the generated code in one file of their headers, & the tests
# - It uses the commands of the Clang build, & a build without Clang isn't linted.
# - The tests include the runtime & the generated code as system headers, so they aren't linted again.
# - On macOS, a clang-tidy that isn't Apple's finds the standard headers in the SDK.
# - The headers find cpp-httplib in the folder CMake found it in, unless it is the system folder.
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
    includes=(-I"$DEP_DIR/include" -I"$CPP_DIR/generated/schema" -I"$CPP_DIR/generated/cpp")
    while IFS= read -r folder; do
        if [[ -f "$folder/httplib.h" && "$folder" != /usr/include ]]; then
            includes+=("-isystem$folder")
        fi
    done <"$clang_build/httplib-includes.txt"
    "${tidy[@]}" "$headers" -- -std=c++20 "${includes[@]}" &
    lint_headers=$!
    find "$CPP_DIR/src" -name '*.cpp' -print0 |
        xargs -0 -P 8 -n 1 "${tidy[@]}" -p "$clang_build" \
            "--extra-arg-before=-isystem$DEP_DIR/include" \
            "--extra-arg-before=-isystem$CPP_DIR/generated/schema" \
            "--extra-arg-before=-isystem$CPP_DIR/generated/cpp"
    wait "$lint_headers"
fi
