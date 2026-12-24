#!/usr/bin/env bash
set -euo pipefail

# Folders
FUZZ_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TEST_DIR="$(cd "$FUZZ_DIR/.." && pwd)"
VECTORS="$TEST_DIR/vectors/encodings.jsonl"
SERVICES="$TEST_DIR/vectors/services.jsonl"

# Arguments: the folder of the seeds, which gets a folder for each target
SEEDS_DIR="${1:?usage: seeds.sh <folder>}"

# Seeds: each test vector after a line with its type, its bytes for `decode` and `builders`, and its
# JSON for `json`
for target in builders decode json router services setters; do
    mkdir -p "$SEEDS_DIR/$target"
done
jq -r '"\(.type) \(.hex)"' "$VECTORS" | sort -u | while read -r type hex; do
    file="vector-$(shasum <<<"$type $hex" | cut -c 1-40)"
    { printf '%s\n' "$type"; xxd -r -p <<<"$hex"; } >"$SEEDS_DIR/decode/$file"
    cp "$SEEDS_DIR/decode/$file" "$SEEDS_DIR/builders/$file"
done
jq -r '"\(.type) \(.json)"' "$VECTORS" | sort -u | while read -r type json; do
    printf '%s\n%s' "$type" "$json" \
        >"$SEEDS_DIR/json/vector-$(shasum <<<"$type $json" | cut -c 1-40)"
done

# Seeds: each vector of a type changed to the next one for `setters`, after a line with the type, the
# length of the first one and an index
jq -r -s 'group_by(.type)[] | . as $vectors | range(length) as $index |
    [$vectors[$index], $vectors[($index + 1) % length]] | select(.[0].hex | length < 512) |
    "\(.[0].type) \($index) \(.[0].hex | length / 2) \(.[0].hex)\(.[1].hex)"' "$VECTORS" |
    sort -u | while read -r type index length hex; do
    { printf '%s\n' "$type"; printf '%02x%02x%s' "$length" "$index" "$hex" | xxd -r -p; } \
        >"$SEEDS_DIR/setters/vector-$(shasum <<<"$type $index $length $hex" | cut -c 1-40)"
done

# Writes a request or a response of the service vectors, which is hex in binary and text in JSON
write_value() {
    if [[ "$1" == binary ]]; then
        xxd -r -p <<<"$2"
    else
        printf '%s' "$2"
    fi
}

# Seeds: each request and response of the service vectors after a line with the path of its call for
# `services`, and after a line with a query and one with a content type too for `router`
jq -r 'select(.status != 404) | "\(.service)/\(.call) \(.format) \(.request, .response // empty)"' \
    "$SERVICES" | sort -u | while read -r path format value; do
    file="vector-$(shasum <<<"$path $format $value" | cut -c 1-40)"
    if [[ "$format" == binary ]]; then
        head="fmt=binary"$'\n'
    else
        head=$'\n'"application/json; charset=utf-8"
    fi
    { printf '%s\n' "$path"; write_value "$format" "$value"; } >"$SEEDS_DIR/services/$file"
    { printf '%s\n%s\n' "$path" "$head"; write_value "$format" "$value"; } \
        >"$SEEDS_DIR/router/$file"
done

# Seeds: each call of the service vectors that isn't found, after a line with its service
jq -r 'select(.status == 404) | "\(.service) \(.call)"' "$SERVICES" | sort -u |
    while read -r service call; do
        printf '%s\n%s' "$service" "$call" >"$SEEDS_DIR/services/name-$service-$call"
    done

# Seeds: each input that found a bug, which `regressions/` keeps
for target in builders decode json router services setters; do
    if [[ -d "$FUZZ_DIR/regressions/$target" ]]; then
        cp "$FUZZ_DIR/regressions/$target/"* "$SEEDS_DIR/$target/"
    fi
done
