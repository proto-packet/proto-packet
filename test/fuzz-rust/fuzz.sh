#!/usr/bin/env bash
set -euo pipefail

# Folders
FUZZ_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TEST_DIR="$(cd "$FUZZ_DIR/.." && pwd)"
CORPUS_DIR="$FUZZ_DIR/corpus"

# Arguments: the target, the seconds to fuzz for, then any more options of libFuzzer
target="${1:?usage: fuzz.sh <target> [seconds] [options]}"
seconds="${2:-60}"
shift $(($# < 2 ? $# : 2))

# Seeds: written to the corpus of each target
"$FUZZ_DIR/seeds.sh" "$CORPUS_DIR"

# Fuzz: cargo-fuzz must run from a package that isn't a fuzz package
cd "$TEST_DIR/test-rust"
cargo +nightly fuzz run --fuzz-dir "$FUZZ_DIR" "$target" -- \
    -max_total_time="$seconds" -timeout=10 "$@"
