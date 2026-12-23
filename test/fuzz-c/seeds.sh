#!/usr/bin/env bash
set -euo pipefail

# Folders
FUZZ_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TEST_DIR="$(cd "$FUZZ_DIR/.." && pwd)"
VECTORS="$TEST_DIR/vectors/encodings.jsonl"

# Arguments: the folder of the seeds, which gets a folder for each target
SEEDS_DIR="${1:?usage: seeds.sh <folder>}"

# Seeds: the bytes of each test vector for `decode`, and its JSON for `json`
mkdir -p "$SEEDS_DIR/decode" "$SEEDS_DIR/json"
jq -r .hex "$VECTORS" | sort -u | while IFS= read -r hex; do
    xxd -r -p <<<"$hex" >"$SEEDS_DIR/decode/vector-$(shasum <<<"$hex" | cut -c 1-40)"
done
jq -r .json "$VECTORS" | sort -u | while IFS= read -r json; do
    printf '%s' "$json" >"$SEEDS_DIR/json/vector-$(shasum <<<"$json" | cut -c 1-40)"
done

# Seeds: each input that failed a target once, in the folder of its target in `regressions/`
for folder in "$FUZZ_DIR/regressions/"*/; do
    target="$(basename "$folder")"
    for file in "$folder"*; do
        cp "$file" "$SEEDS_DIR/$target/regression-$(basename "$file")"
    done
done
