#!/usr/bin/env bash
set -euo pipefail

# Folders
JS_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$JS_DIR/../.." && pwd)"
DEP_DIR="$ROOT_DIR/dep/dep-typescript"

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
"$PACKET" compile --lang javascript "$ROOT_DIR/test/schema" "$JS_DIR/src"
"$PACKET" compile --lang javascript "$JS_DIR/schema" "$JS_DIR/renames"

# Test Project: Install, Format (the generated code is already formatted), Lint & Test
cd "$JS_DIR"
npm ci --no-audit --no-fund --loglevel=error
npx prettier --check --log-level=warn src renames
npx prettier --write --log-level=warn .
npx tsc -p .
node --test
