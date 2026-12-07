#!/usr/bin/env bash
set -euo pipefail

# Folders
FUZZ_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TEST_DIR="$(cd "$FUZZ_DIR/.." && pwd)"
VECTORS="$TEST_DIR/vectors/encodings.jsonl"

# Arguments: the folder of the seeds, which gets a folder for each target
SEEDS_DIR="${1:?usage: seeds.sh <folder>}"

# Seeds: the bytes of each test vector for `decode`, its JSON for `json`, & both for `services`
mkdir -p "$SEEDS_DIR/decode" "$SEEDS_DIR/json" "$SEEDS_DIR/services" "$SEEDS_DIR/setters"
jq -r .hex "$VECTORS" | sort -u | while IFS= read -r hex; do
    name="vector-$(shasum <<<"$hex" | cut -c 1-40)"
    xxd -r -p <<<"$hex" | tee "$SEEDS_DIR/decode/$name" >"$SEEDS_DIR/services/$name"
done
jq -r .json "$VECTORS" | sort -u | while IFS= read -r json; do
    name="vector-$(shasum <<<"$json" | cut -c 1-40)"
    printf '%s' "$json" | tee "$SEEDS_DIR/json/$name" >"$SEEDS_DIR/services/$name"
done

# Seeds: both again for `router`, each after a line with a query & a line with a content type
mkdir -p "$SEEDS_DIR/router"
for seed in "$SEEDS_DIR/decode/"vector-*; do
    { printf 'fmt=binary\napplication/octet-stream\n'; cat "$seed"; } \
        >"$SEEDS_DIR/router/$(basename "$seed")"
done
for seed in "$SEEDS_DIR/json/"vector-*; do
    { printf 'fmt=json\napplication/json; charset=utf-8\n'; cat "$seed"; } \
        >"$SEEDS_DIR/router/$(basename "$seed")"
done

# Seeds: each schema file of the tests for `fmt`
mkdir -p "$SEEDS_DIR/fmt"
find "$TEST_DIR" -name '*.pps' -type f -not -path '*/target/*' | while IFS= read -r file; do
    cp "$file" "$SEEDS_DIR/fmt/schema-$(shasum "$file" | cut -c 1-40)"
done

# Seeds: each test vector after the one before it of its type for `setters`
# The length of the first one is the first byte, & the index of an element is the next one
previous_type=""
previous_hex=""
jq -r '"\(.type) \(.hex)"' "$VECTORS" | while read -r type hex; do
    if [[ "$type" == "$previous_type" && ${#previous_hex} -lt 512 ]]; then
        len="$(printf '%02x' $((${#previous_hex} / 2)))"
        name="vector-$(shasum <<<"$previous_hex $hex" | cut -c 1-40)"
        xxd -r -p <<<"${len}00$previous_hex$hex" >"$SEEDS_DIR/setters/$name"
    fi
    previous_type="$type"
    previous_hex="$hex"
done
