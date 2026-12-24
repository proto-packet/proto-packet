#!/usr/bin/env bash
set -euo pipefail

# Folders
FUZZ_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CPP_DIR="$(cd "$FUZZ_DIR/../test-cpp" && pwd)"
CORPUS_DIR="$FUZZ_DIR/corpus"
ARTIFACTS_DIR="$FUZZ_DIR/artifacts"

# Tools: a compiler with libFuzzer, which Apple's clang lacks
CXX="${CXX:-clang++}"
CMAKE="${CMAKE:-cmake}"
BUILD_DIR="${BUILD_DIR:-$FUZZ_DIR/build}"

# Arguments: the target, the seconds to fuzz for, then any more options of libFuzzer
target="${1:?usage: fuzz.sh <target> [seconds] [options]}"
seconds="${2:-60}"
shift $(($# < 2 ? $# : 2))

# Build: optimized, with libFuzzer and the sanitizers
"$CMAKE" -S "$CPP_DIR" -B "$BUILD_DIR" -DCMAKE_CXX_COMPILER="$CXX" \
    -DCMAKE_BUILD_TYPE=RelWithDebInfo -DPROTO_PACKET_LIBFUZZER=ON >/dev/null
"$CMAKE" --build "$BUILD_DIR" --parallel --target "fuzz_$target"

# Seeds: written to the corpus of each target
"$FUZZ_DIR/seeds.sh" "$CORPUS_DIR"

# Fuzz
mkdir -p "$ARTIFACTS_DIR/$target"
"$BUILD_DIR/fuzz_$target" -max_total_time="$seconds" -timeout=10 \
    -artifact_prefix="$ARTIFACTS_DIR/$target/" "$@" "$CORPUS_DIR/$target"
