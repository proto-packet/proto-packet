#!/usr/bin/env bash
set -euo pipefail

# Folders
PYTHON_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TEST_DIR="$(cd "$PYTHON_DIR/.." && pwd)"
ROOT_DIR="$(cd "$TEST_DIR/.." && pwd)"
DEP_DIR="$ROOT_DIR/dep/dep-python"

# Tools: the compiler, a Python of 3.12 or later, and `uvx`, which runs the pinned ruff and mypy
# - Without `PYTHON`, the Python is the first of the newer versions on the path.
PACKET="${PACKET:-$ROOT_DIR/compile/target/debug/packet}"
if [[ -z "${PYTHON:-}" ]]; then
    for PYTHON in python3.14 python3.13 python3.12 python3; do
        if command -v "$PYTHON" >/dev/null; then
            break
        fi
    done
fi
if ! "$PYTHON" -c 'import sys; sys.exit(sys.version_info < (3, 12))'; then
    echo "expected Python 3.12 or later, set PYTHON to it: $PYTHON" >&2
    exit 1
fi
ruff() {
    uvx --python "$PYTHON" ruff@0.17.6 "$@"
}
mypy() {
    uvx --python "$PYTHON" mypy@2.4.1 "$@"
}

# Python writes no `__pycache__` folder, so the build leaves no files behind
export PYTHONDONTWRITEBYTECODE=1

# Compile Schema: the shared test schema, and the schema of the names only Python has
"$PACKET" compile --lang python "$TEST_DIR/schema" "$PYTHON_DIR/proto_packet_test"
"$PACKET" compile --lang python "$PYTHON_DIR/schema" "$PYTHON_DIR/proto_packet_names"

# Compile Dependencies: each project in its own package folder under `dependencies/`
LINKED_DIR="$TEST_DIR/test-dependencies"
for project in core cards game; do
    "$PACKET" compile --lang python "$LINKED_DIR/$project/schema" \
        "$PYTHON_DIR/dependencies/$project/proto_packet_test_$project"
done

# Name Errors: each schema file fails with the error code on its first line
for file in "$PYTHON_DIR/errors/"*.pps; do
    code="$(head -n 1 "$file" | sed -n 's|^// error: ||p')"
    if output="$("$PACKET" gen --lang python "$file" 2>&1)" ||
        [[ -z "$code" || "$output" != *"error[$code]"* ]]; then
        echo "expected ${code:-an error code}: $file" >&2
        echo "$output" >&2
        exit 1
    fi
done

# Project Errors: the first schema file of each project has the error code on its first line
for project in "$PYTHON_DIR/errors/"*/; do
    file="$(find "$project" -name '*.pps' | LC_ALL=C sort | head -n 1)"
    code="$(head -n 1 "$file" | sed -n 's|^// error: ||p')"
    if output="$("$PACKET" check --lang python "$project" 2>&1)" ||
        [[ -z "$code" || "$output" != *"error[$code]"* ]]; then
        echo "expected ${code:-an error code}: $project" >&2
        echo "$output" >&2
        exit 1
    fi
done

# Generated Code: formatted as ruff formats it, and no lint or type errors
GEN_DIRS=(
    "$PYTHON_DIR/proto_packet_test"
    "$PYTHON_DIR/proto_packet_names"
    "$PYTHON_DIR/dependencies/core/proto_packet_test_core"
    "$PYTHON_DIR/dependencies/cards/proto_packet_test_cards"
    "$PYTHON_DIR/dependencies/game/proto_packet_test_game"
)
ruff format --no-cache --check "${GEN_DIRS[@]}"
wide="$(mktemp -d)"
"$PACKET" compile --lang python "$ROOT_DIR/test/wide" "$wide"
ruff format --no-cache --check --config "$PYTHON_DIR/pyproject.toml" "$wide"
rm -r "$wide"
ruff check --no-cache "${GEN_DIRS[@]}"

# Runtime and Tests: Format, Lint and Type Check
ruff format --no-cache "$DEP_DIR" "$PYTHON_DIR/tests"
ruff check --no-cache "$DEP_DIR" "$PYTHON_DIR/tests"
mypy --cache-dir=/dev/null --config-file "$DEP_DIR/pyproject.toml" "$DEP_DIR/src"
mypy --cache-dir=/dev/null --config-file "$PYTHON_DIR/pyproject.toml" \
    "${GEN_DIRS[@]}" "$PYTHON_DIR/tests"

# Test: the vectors, the one encoding of each and the tests of the API, with the runtime from source
DEPS_PATH="$PYTHON_DIR/dependencies/core:$PYTHON_DIR/dependencies/cards:$PYTHON_DIR/dependencies/game"
PYTHONPATH="$DEP_DIR/src:$PYTHON_DIR:$DEPS_PATH" "$PYTHON" -m unittest discover --quiet \
    --start-directory "$PYTHON_DIR/tests" --top-level-directory "$PYTHON_DIR"

# Target Folder: the code compiles again after Python wrote its `__pycache__` folders to it
work="$(mktemp -d)"
"$PACKET" compile --lang python "$LINKED_DIR/core/schema" "$work/proto_packet_test_core"
"$PYTHON" -m compileall -q "$work"
if [[ -z "$(find "$work" -name __pycache__)" ]]; then
    echo "expected Python to write a __pycache__ folder: $work" >&2
    exit 1
fi
"$PACKET" compile --lang python "$LINKED_DIR/core/schema" "$work/proto_packet_test_core"
rm -r "$work"

# Changed Dependency: importing fails when a dependency is from another version of its schema
work="$(mktemp -d)"
cp -R "$LINKED_DIR/core/schema" "$work/schema"
sed -i.bak "s|    units: u32;|    units: u64;|" "$work/schema/money.pps"
"$PACKET" compile --lang python "$work/schema" "$work/proto_packet_test_core"
if output="$(PYTHONPATH="$DEP_DIR/src:$work:$PYTHON_DIR/dependencies/cards:$PYTHON_DIR/dependencies/game" \
    "$PYTHON" -c 'import proto_packet_test_game.table' 2>&1)" ||
    [[ "$output" != *'money.Amount` is from another version of its schema'* ]]; then
    echo "expected changed dependency import to fail: $work" >&2
    echo "$output" >&2
    exit 1
fi
rm -r "$work"
