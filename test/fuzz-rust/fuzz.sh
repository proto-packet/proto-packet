#!/usr/bin/env bash
set -euo pipefail

# Folders
FUZZ_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TEST_DIR="$(cd "$FUZZ_DIR/.." && pwd)"
CORPUS_DIR="$FUZZ_DIR/corpus/decode"

# Arguments: the seconds to fuzz for, then any more options of libFuzzer
seconds="${1:-60}"
shift || true

# Seeds: the bytes of each test vector
mkdir -p "$CORPUS_DIR"
sed -n 's/.*"hex":"\([0-9a-f]*\)"}$/\1/p' "$TEST_DIR/vectors/encodings.jsonl" | sort -u |
    while read -r hex; do
        xxd -r -p <<<"$hex" >"$CORPUS_DIR/vector-$(shasum <<<"$hex" | cut -c 1-40)"
    done

# Fuzz: cargo-fuzz must run from a package that isn't a fuzz package
cd "$TEST_DIR/test-rust"
cargo +nightly fuzz run --fuzz-dir "$FUZZ_DIR" decode -- \
    -max_total_time="$seconds" -timeout=10 "$@"
