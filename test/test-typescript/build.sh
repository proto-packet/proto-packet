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

# Runtime: Install, Format, Lint (the strict type check), Build and Test
cd "$DEP_DIR"
npm ci --no-audit --no-fund --loglevel=error
npx prettier --write --log-level=warn .
npx tsc -p tests
npx tsc
node --test

# Compile Schema: the test schema, the renames and wide types, and the dependency projects
"$PACKET" compile --lang typescript "$ROOT_DIR/test/schema" "$TS_DIR/src"
"$PACKET" compile --lang typescript "$TS_DIR/schema" "$TS_DIR/renames"
"$PACKET" compile --lang typescript "$ROOT_DIR/test/test-dependencies/core/schema" "$TS_DIR/dependencies/core/src"
"$PACKET" compile --lang typescript "$ROOT_DIR/test/test-dependencies/cards/schema" "$TS_DIR/dependencies/cards/src"
"$PACKET" compile --lang typescript "$ROOT_DIR/test/test-dependencies/game/schema" "$TS_DIR/dependencies/game/src"

# Compile JSON Types: the types of the JSON of the same projects
"$PACKET" compile --lang typescript --json-types "$ROOT_DIR/test/schema" "$TS_DIR/json/src"
"$PACKET" compile --lang typescript --json-types "$TS_DIR/schema" "$TS_DIR/json/renames"
for project in core cards game; do
    "$PACKET" compile --lang typescript --json-types "$ROOT_DIR/test/test-dependencies/$project/schema" \
        "$TS_DIR/json/dependencies/$project"
done

# Name Errors: each schema file or project fails with the error code on its first line
for file in "$TS_DIR/errors/"*.pps; do
    code="$(head -n 1 "$file" | sed -n 's|^// error: ||p')"
    if output="$("$PACKET" gen --lang typescript "$file" 2>&1)" ||
        [[ -z "$code" || "$output" != *"error[$code]"* ]]; then
        echo "expected ${code:-an error code}: $file" >&2
        echo "$output" >&2
        exit 1
    fi

    # The names only conflict in the code, which the JSON types don't have
    "$PACKET" gen --lang typescript --json-types "$file" >/dev/null
done
for dir in "$TS_DIR/errors/"*/; do
    file="$(find "$dir" -maxdepth 1 -name '*.pps' | head -n 1)"
    code="$(head -n 1 "$file" | sed -n 's|^// error: ||p')"
    if output="$("$PACKET" check --lang typescript "$dir" 2>&1)" ||
        [[ -z "$code" || "$output" != *"error[$code]"* ]]; then
        echo "expected ${code:-an error code}: $dir" >&2
        echo "$output" >&2
        exit 1
    fi
done

# Test Project: Install, Format (the generated code is already formatted), Lint and Test
cd "$TS_DIR"
npm ci --no-audit --no-fund --loglevel=error
npx prettier --check --log-level=warn src renames dependencies/core/src dependencies/cards/src dependencies/game/src
npx prettier --check --log-level=warn json/src json/renames json/dependencies
wide="$(mktemp -d)"
"$PACKET" compile --lang typescript "$ROOT_DIR/test/wide" "$wide"
npx prettier --config prettier.config.js --check --log-level=warn "$wide"
rm -r "$wide"
npx prettier --write --log-level=warn .
npx tsc -p .
npx tsc -p json
node --test

# Generated Code: no reports of the recommended rules of ESLint, which needs an earlier TypeScript
npm --prefix lint ci --no-audit --no-fund --loglevel=error
lint/node_modules/.bin/eslint --config lint/eslint.config.js --max-warnings 0 \
    src renames dependencies/core/src dependencies/cards/src dependencies/game/src json/src json/renames

# Changed Dependency: a dependency compiled from another version of its schema fails at load
CHANGED_DIR="$(mktemp -d)"
trap 'rm -rf "$CHANGED_DIR"' EXIT
cp -R "$ROOT_DIR/test/test-dependencies/core/schema" "$CHANGED_DIR/schema"
sed 's/units: u32;/units: u64;/' "$CHANGED_DIR/schema/money.pps" > "$CHANGED_DIR/schema/money.pps.tmp"
mv "$CHANGED_DIR/schema/money.pps.tmp" "$CHANGED_DIR/schema/money.pps"
mkdir -p "$CHANGED_DIR/node_modules" "$CHANGED_DIR/packages/core"
ln -s "$DEP_DIR" "$CHANGED_DIR/node_modules/proto-packet"
cp "$TS_DIR/dependencies/core/package.json" "$CHANGED_DIR/packages/core/package.json"
"$PACKET" compile --lang typescript "$CHANGED_DIR/schema" "$CHANGED_DIR/packages/core/src"
cp -R "$TS_DIR/dependencies/cards" "$CHANGED_DIR/packages/cards"
cp -R "$TS_DIR/dependencies/game" "$CHANGED_DIR/packages/game"
ln -s "$CHANGED_DIR/packages/core" "$CHANGED_DIR/node_modules/proto-packet-test-core"
ln -s "$CHANGED_DIR/packages/cards" "$CHANGED_DIR/node_modules/proto-packet-test-cards"
ln -s "$CHANGED_DIR/packages/game" "$CHANGED_DIR/node_modules/proto-packet-test-game"
if output="$(cd "$CHANGED_DIR" && node --input-type=module -e "await import('proto-packet-test-game/table')" 2>&1)" ||
    [[ "$output" != *'is from another version of its schema'* ]]; then
    echo "expected a changed dependency error" >&2
    echo "$output" >&2
    exit 1
fi

# Fuzz Targets: Install, Format, Lint and Run each target over its seeds, which needs no fuzzer
cd "$FUZZ_DIR"
npm ci --no-audit --no-fund --loglevel=error
npx prettier --write --log-level=warn .
npx tsc -p .
node --test

# Benchmarks: Install, Format and Lint, since a run takes a while
cd "$BENCH_DIR"
npm ci --no-audit --no-fund --loglevel=error
npx prettier --write --log-level=warn .
npx tsc -p .
