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
find "$CPP_DIR/generated" -name '*.hpp' -print0 |
    xargs -0 -P 8 -I {} bash -c 'echo "#include \"$1\"" |
        "$2" -std=c++20 -Wall -Wextra -Wpedantic -Werror -I"$3/include" -fsyntax-only -x c++ -' \
        _ {} "${compilers[0]}" "$DEP_DIR"

# Build & Test: with each compiler, under AddressSanitizer & UndefinedBehaviorSanitizer
for compiler in "${compilers[@]}"; do
    build="$BUILD_DIR/${compiler//\//_}"
    "$CMAKE" -S "$CPP_DIR" -B "$build" -DCMAKE_CXX_COMPILER="$compiler" -DCMAKE_BUILD_TYPE=Debug \
        -DCMAKE_EXPORT_COMPILE_COMMANDS=ON >/dev/null
    "$CMAKE" --build "$build" --parallel
    "$build/tests"
done

# Lint: the runtime, the generated code & the tests, with the commands of the first build
# - On macOS, a clang-tidy that isn't Apple's finds the standard headers in the SDK.
tidy_args=()
if command -v xcrun >/dev/null; then
    tidy_args+=("--extra-arg=-isysroot$(xcrun --show-sdk-path)")
fi
find "$CPP_DIR/src" -name '*.cpp' -print0 |
    xargs -0 -P 8 -n 1 "$CLANG_TIDY" --quiet --config-file="$DEP_DIR/.clang-tidy" \
        -p "$BUILD_DIR/${compilers[0]//\//_}" ${tidy_args[@]+"${tidy_args[@]}"}
