#!/usr/bin/env bash
set -euo pipefail

# Folders
TS_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$TS_DIR/../.." && pwd)"
DEP_DIR="$ROOT_DIR/dep/dep-typescript"
FUZZ_DIR="$ROOT_DIR/test/fuzz-typescript"
BENCH_DIR="$ROOT_DIR/test/bench-typescript"

# Compiler: the one of the caller, or the debug build of this repository
PACKET="${PACKET:-$ROOT_DIR/compile/target/debug/packet}"

# Runtime: Install, Format, Lint (the strict type check), Build & Test
cd "$DEP_DIR"
npm ci --no-audit --no-fund --loglevel=error
npx prettier --write --log-level=warn .
npx tsc -p tests
npx tsc
node --test

# Compile Schema: the test schema, & the renames & wide types of this language
"$PACKET" compile --lang typescript "$ROOT_DIR/test/schema" "$TS_DIR/src"
"$PACKET" compile --lang typescript "$TS_DIR/schema" "$TS_DIR/renames"

# Name Errors: each schema file fails with the error code on its first line
for file in "$TS_DIR/errors/"*.pps; do
    code="$(head -n 1 "$file" | sed -n 's|^// error: ||p')"
    if output="$("$PACKET" gen --lang typescript "$file" 2>&1)" ||
        [[ -z "$code" || "$output" != *"error[$code]"* ]]; then
        echo "expected ${code:-an error code}: $file" >&2
        echo "$output" >&2
        exit 1
    fi
done

# Test Project: Install, Format (the generated code is already formatted), Lint & Test
cd "$TS_DIR"
npm ci --no-audit --no-fund --loglevel=error
npx prettier --check --log-level=warn src renames
npx prettier --write --log-level=warn .
npx tsc -p .
node --test

# Fuzz Targets: Install, Format, Lint & Run each target over its seeds, which needs no fuzzer
cd "$FUZZ_DIR"
npm ci --no-audit --no-fund --loglevel=error
npx prettier --write --log-level=warn .
npx tsc -p .
node --test

# Benchmarks: Install, Format & Lint, since a run takes a while
cd "$BENCH_DIR"
npm ci --no-audit --no-fund --loglevel=error
npx prettier --write --log-level=warn .
npx tsc -p .
