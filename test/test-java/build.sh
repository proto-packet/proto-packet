#!/usr/bin/env bash
set -euo pipefail

# Folders
TEST_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$TEST_DIR/../.." && pwd)"
DEP_DIR="$ROOT_DIR/dep/dep-java"

# Compiler: the debug build of the compiler, unless `PACKET` names another
PACKET="${PACKET:-$ROOT_DIR/compile/target/debug/packet}"

# Java: the one in `JAVA_HOME`, or the one inside RustRover without it (ex: on macOS)
RUSTROVER_JAVA="/Applications/RustRover.app/Contents/jbr/Contents/Home"
if [[ -z "${JAVA_HOME:-}" && -d "$RUSTROVER_JAVA" ]]; then
    export JAVA_HOME="$RUSTROVER_JAVA"
fi

# Generate: the code of the test schema, in a folder that holds only generated files
"$PACKET" compile --lang java "$ROOT_DIR/test/schema" "$TEST_DIR/src/main/java"

# Generate: the code of the Java renames, in a root package
"$PACKET" compile --lang java --package io.github.protopacket.test "$TEST_DIR/schema" \
    "$TEST_DIR/src/renames/java"

# Name Errors: each schema file fails with the error code on its first line
"$PACKET" fmt --check "$TEST_DIR/errors"
for file in "$TEST_DIR/errors/"*.pps; do
    code="$(head -n 1 "$file" | sed -n 's|^// error: ||p')"
    if output="$("$PACKET" gen --lang java "$file" 2>&1)" ||
        [[ -z "$code" || "$output" != *"error[$code]"* ]]; then
        echo "expected ${code:-an error code}: $file" >&2
        echo "$output" >&2
        exit 1
    fi
done

# Runtime: format, compile with every lint as an error, check the docs & test
"$DEP_DIR/gradlew" --quiet --project-dir "$DEP_DIR" format build javadoc

# Tests: format the tests, check that the formatter leaves the generated code as it is, compile
# them with every lint as an error, check the docs of the generated code & run the tests
"$TEST_DIR/gradlew" --quiet --project-dir "$TEST_DIR" format checkFormat build javadoc
