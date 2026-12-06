#!/usr/bin/env bash
set -euo pipefail

# Folders
FUZZ_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TEST_DIR="$(cd "$FUZZ_DIR/.." && pwd)"
CORPUS_DIR="$FUZZ_DIR/corpus"
VECTORS="$TEST_DIR/vectors/encodings.jsonl"

# Arguments: the target, the seconds to fuzz for, then any more options of libFuzzer
target="${1:?usage: fuzz.sh <target> [seconds] [options]}"
seconds="${2:-60}"
shift $(($# < 2 ? $# : 2))

# Seeds: the bytes of each test vector for `decode`, its JSON for `json`, & both for `services`
mkdir -p "$CORPUS_DIR/decode" "$CORPUS_DIR/json" "$CORPUS_DIR/services" "$CORPUS_DIR/setters"
jq -r .hex "$VECTORS" | sort -u | while IFS= read -r hex; do
    name="vector-$(shasum <<<"$hex" | cut -c 1-40)"
    xxd -r -p <<<"$hex" | tee "$CORPUS_DIR/decode/$name" >"$CORPUS_DIR/services/$name"
done
jq -r .json "$VECTORS" | sort -u | while IFS= read -r json; do
    name="vector-$(shasum <<<"$json" | cut -c 1-40)"
    printf '%s' "$json" | tee "$CORPUS_DIR/json/$name" >"$CORPUS_DIR/services/$name"
done

# Seeds: both again for `router`, each after a line with a query & a line with a content type
mkdir -p "$CORPUS_DIR/router"
for seed in "$CORPUS_DIR/decode/"vector-*; do
    { printf 'fmt=binary\napplication/octet-stream\n'; cat "$seed"; } \
        >"$CORPUS_DIR/router/$(basename "$seed")"
done
for seed in "$CORPUS_DIR/json/"vector-*; do
    { printf 'fmt=json\napplication/json; charset=utf-8\n'; cat "$seed"; } \
        >"$CORPUS_DIR/router/$(basename "$seed")"
done

# Seeds: each schema file of the tests for `fmt`
mkdir -p "$CORPUS_DIR/fmt"
find "$TEST_DIR" -name '*.pps' -type f -not -path '*/target/*' | while IFS= read -r file; do
    cp "$file" "$CORPUS_DIR/fmt/schema-$(shasum "$file" | cut -c 1-40)"
done

# Seeds: each test vector after the one before it of its type for `setters`
# The length of the first one is the first byte, & the index of an element is the next one
previous_type=""
previous_hex=""
jq -r '"\(.type) \(.hex)"' "$VECTORS" | while read -r type hex; do
    if [[ "$type" == "$previous_type" && ${#previous_hex} -lt 512 ]]; then
        len="$(printf '%02x' $((${#previous_hex} / 2)))"
        name="vector-$(shasum <<<"$previous_hex $hex" | cut -c 1-40)"
        xxd -r -p <<<"${len}00$previous_hex$hex" >"$CORPUS_DIR/setters/$name"
    fi
    previous_type="$type"
    previous_hex="$hex"
done

# Fuzz: cargo-fuzz must run from a package that isn't a fuzz package
cd "$TEST_DIR/test-rust"
cargo +nightly fuzz run --fuzz-dir "$FUZZ_DIR" "$target" -- \
    -max_total_time="$seconds" -timeout=10 "$@"
