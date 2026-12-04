#!/usr/bin/env bash
set -euo pipefail

# Folders
FUZZ_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TEST_DIR="$(cd "$FUZZ_DIR/.." && pwd)"
VECTORS="$TEST_DIR/vectors/encodings.jsonl"

# Arguments: the target, the seconds to fuzz for, then any more options of libFuzzer
target="${1:?usage: fuzz.sh <target> [seconds] [options]}"
seconds="${2:-60}"
shift $(($# < 2 ? $# : 2))

# Seeds: the bytes of each test vector for `decode`, & its JSON for `json`
mkdir -p "$FUZZ_DIR/corpus/decode" "$FUZZ_DIR/corpus/json"
jq -r .hex "$VECTORS" | sort -u | while IFS= read -r hex; do
    xxd -r -p <<<"$hex" >"$FUZZ_DIR/corpus/decode/vector-$(shasum <<<"$hex" | cut -c 1-40)"
done
jq -r .json "$VECTORS" | sort -u | while IFS= read -r json; do
    printf '%s' "$json" >"$FUZZ_DIR/corpus/json/vector-$(shasum <<<"$json" | cut -c 1-40)"
done

# Fuzz: cargo-fuzz must run from a package that isn't a fuzz package
cd "$TEST_DIR/test-rust"
cargo +nightly fuzz run --fuzz-dir "$FUZZ_DIR" "$target" -- \
    -max_total_time="$seconds" -timeout=10 "$@"
