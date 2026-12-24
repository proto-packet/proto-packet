#!/usr/bin/env bash
set -euo pipefail

# Folders
JS_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$JS_DIR/../.." && pwd)"
DEP_DIR="$ROOT_DIR/dep/dep-typescript"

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
"$PACKET" compile --lang javascript "$ROOT_DIR/test/schema" "$JS_DIR/src"
"$PACKET" compile --lang javascript "$JS_DIR/schema" "$JS_DIR/renames"
"$PACKET" compile --lang javascript "$ROOT_DIR/test/test-dependencies/core/schema" "$JS_DIR/dependencies/core/src"
"$PACKET" compile --lang javascript "$ROOT_DIR/test/test-dependencies/cards/schema" "$JS_DIR/dependencies/cards/src"
"$PACKET" compile --lang javascript "$ROOT_DIR/test/test-dependencies/game/schema" "$JS_DIR/dependencies/game/src"

# Name Errors: each schema project fails with the error code on its first line
for dir in "$JS_DIR/errors/"*/; do
    file="$(find "$dir" -maxdepth 1 -name '*.pps' | head -n 1)"
    code="$(head -n 1 "$file" | sed -n 's|^// error: ||p')"
    if output="$("$PACKET" check --lang javascript "$dir" 2>&1)" ||
        [[ -z "$code" || "$output" != *"error[$code]"* ]]; then
        echo "expected ${code:-an error code}: $dir" >&2
        echo "$output" >&2
        exit 1
    fi
done

# Test Project: Install, Format (the generated code is already formatted), Lint and Test
cd "$JS_DIR"
npm ci --no-audit --no-fund --loglevel=error
npx prettier --check --log-level=warn src renames dependencies/core/src dependencies/cards/src dependencies/game/src
wide="$(mktemp -d)"
"$PACKET" compile --lang javascript "$ROOT_DIR/test/wide" "$wide"
npx prettier --config prettier.config.js --check --log-level=warn "$wide"
rm -r "$wide"
npx prettier --write --log-level=warn .
npx tsc -p .
node --test

# Changed Dependency: a dependency compiled from another version of its schema fails at load
CHANGED_DIR="$(mktemp -d)"
trap 'rm -rf "$CHANGED_DIR"' EXIT
cp -R "$ROOT_DIR/test/test-dependencies/core/schema" "$CHANGED_DIR/schema"
sed 's/units: u32;/units: u64;/' "$CHANGED_DIR/schema/money.pps" > "$CHANGED_DIR/schema/money.pps.tmp"
mv "$CHANGED_DIR/schema/money.pps.tmp" "$CHANGED_DIR/schema/money.pps"
mkdir -p "$CHANGED_DIR/node_modules" "$CHANGED_DIR/packages/core"
ln -s "$DEP_DIR" "$CHANGED_DIR/node_modules/proto-packet"
cp "$JS_DIR/dependencies/core/package.json" "$CHANGED_DIR/packages/core/package.json"
"$PACKET" compile --lang javascript "$CHANGED_DIR/schema" "$CHANGED_DIR/packages/core/src"
cp -R "$JS_DIR/dependencies/cards" "$CHANGED_DIR/packages/cards"
cp -R "$JS_DIR/dependencies/game" "$CHANGED_DIR/packages/game"
ln -s "$CHANGED_DIR/packages/core" "$CHANGED_DIR/node_modules/proto-packet-test-core"
ln -s "$CHANGED_DIR/packages/cards" "$CHANGED_DIR/node_modules/proto-packet-test-cards"
ln -s "$CHANGED_DIR/packages/game" "$CHANGED_DIR/node_modules/proto-packet-test-game"
if output="$(cd "$CHANGED_DIR" && node --input-type=module -e "await import('proto-packet-test-game/table')" 2>&1)" ||
    [[ "$output" != *'is from another version of its schema'* ]]; then
    echo "expected a changed dependency error" >&2
    echo "$output" >&2
    exit 1
fi
