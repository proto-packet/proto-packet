#!/usr/bin/env bash
set -euo pipefail

# Folders
PYTHON_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TEST_DIR="$(cd "$PYTHON_DIR/.." && pwd)"
ROOT_DIR="$(cd "$TEST_DIR/.." && pwd)"
DEP_DIR="$ROOT_DIR/dep/dep-python"

# Tools: the compiler, a Python of 3.12 or later, & `uvx`, which runs the pinned ruff & mypy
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

# Python writes no `__pycache__` folder, which would make a target folder hold a file the compiler
# didn't write
export PYTHONDONTWRITEBYTECODE=1

# Compile Schema: the shared test schema, & the schema of the names only Python has
"$PACKET" compile --lang python "$TEST_DIR/schema" "$PYTHON_DIR/proto_packet_test"
"$PACKET" compile --lang python "$PYTHON_DIR/schema" "$PYTHON_DIR/proto_packet_names"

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

# Generated Code: formatted as ruff formats it, & no lint or type errors
ruff format --no-cache --check "$PYTHON_DIR/proto_packet_test" "$PYTHON_DIR/proto_packet_names"
ruff check --no-cache "$PYTHON_DIR/proto_packet_test" "$PYTHON_DIR/proto_packet_names"

# Runtime & Tests: Format, Lint & Type Check
ruff format --no-cache "$DEP_DIR" "$PYTHON_DIR/tests"
ruff check --no-cache "$DEP_DIR" "$PYTHON_DIR/tests"
mypy --cache-dir=/dev/null --config-file "$DEP_DIR/pyproject.toml" "$DEP_DIR/src"
mypy --cache-dir=/dev/null --config-file "$PYTHON_DIR/pyproject.toml" \
    "$PYTHON_DIR/proto_packet_test" "$PYTHON_DIR/proto_packet_names" "$PYTHON_DIR/tests"

# Test: the vectors, the one encoding of each & the tests of the API, with the runtime from source
PYTHONPATH="$DEP_DIR/src:$PYTHON_DIR" "$PYTHON" -m unittest discover --quiet \
    --start-directory "$PYTHON_DIR/tests" --top-level-directory "$PYTHON_DIR"
