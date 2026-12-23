#!/usr/bin/env bash
set -euo pipefail

# Folders
FUZZ_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TEST_DIR="$(cd "$FUZZ_DIR/.." && pwd)"
VECTORS="$TEST_DIR/vectors/encodings.jsonl"

# Arguments: the folder of the seeds, which gets a folder for each target
SEEDS_DIR="${1:?usage: seeds.sh <folder>}"

# Seeds: each test vector after a line with its type, its bytes for `decode` and its JSON for `json`
mkdir -p "$SEEDS_DIR/decode" "$SEEDS_DIR/json"
jq -r '"\(.type) \(.hex)"' "$VECTORS" | sort -u | while read -r type hex; do
    { printf '%s\n' "$type"; xxd -r -p <<<"$hex"; } \
        >"$SEEDS_DIR/decode/vector-$(shasum <<<"$type $hex" | cut -c 1-40)"
done
jq -r '"\(.type) \(.json)"' "$VECTORS" | sort -u | while read -r type json; do
    printf '%s\n%s' "$type" "$json" \
        >"$SEEDS_DIR/json/vector-$(shasum <<<"$type $json" | cut -c 1-40)"
done

# Seeds: each input that found a bug, which `regressions/` keeps
for target in decode json; do
    if [[ -d "$FUZZ_DIR/regressions/$target" ]]; then
        cp "$FUZZ_DIR/regressions/$target/"* "$SEEDS_DIR/$target/"
    fi
done
