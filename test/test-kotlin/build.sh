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
"$PACKET" compile --lang kotlin "$ROOT_DIR/test/schema" "$TEST_DIR/src/main/kotlin"

# Generate: the code of the Kotlin renames, in a root package
"$PACKET" compile --lang kotlin --package io.github.protopacket.test "$TEST_DIR/schema" \
    "$TEST_DIR/src/renames/kotlin"

# Generate: the code of services with `suspend` calls, in a root package
"$PACKET" fmt --check "$TEST_DIR/coroutines"
"$PACKET" compile --lang kotlin --coroutines --package io.github.protopacket.test.suspending \
    "$TEST_DIR/coroutines" "$TEST_DIR/src/coroutines/kotlin"

# Generate: the code of the projects that depend on each other, in the package of each
LINKED_DIR="$ROOT_DIR/test/test-dependencies"
for project in core cards game; do
    "$PACKET" compile --lang kotlin "$LINKED_DIR/$project/schema" \
        "$TEST_DIR/dependencies/$project/src/main/kotlin"
done

# Generate: the code of another version of a dependency, which the code of the others doesn't load
work="$(mktemp -d)"
cp -R "$LINKED_DIR/core/schema" "$work"
sed -i.bak "s|    units: u32;|    units: u64;|" "$work/schema/money.pps"
"$PACKET" compile --lang kotlin "$work/schema" "$TEST_DIR/dependencies/changed/build/changed"
rm -r "$work"

# Name Errors: each schema file fails with the error code on its first line
"$PACKET" fmt --check "$TEST_DIR/errors"
for file in "$TEST_DIR/errors/"*.pps; do
    code="$(head -n 1 "$file" | sed -n 's|^// error: ||p')"
    if output="$("$PACKET" gen --lang kotlin "$file" 2>&1)" ||
        [[ -z "$code" || "$output" != *"error[$code]"* ]]; then
        echo "expected ${code:-an error code}: $file" >&2
        echo "$output" >&2
        exit 1
    fi
done

# Project Errors: the first schema file of each project has the error code on its first line
for project in "$TEST_DIR/errors/"*/; do
    file="$(find "$project" -name '*.pps' | sort | head -n 1)"
    code="$(head -n 1 "$file" | sed -n 's|^// error: ||p')"
    if output="$("$PACKET" check --lang kotlin "$project" 2>&1)" ||
        [[ -z "$code" || "$output" != *"error[$code]"* ]]; then
        echo "expected ${code:-an error code}: $project" >&2
        echo "$output" >&2
        exit 1
    fi
done

# Runtime: format, compile with every lint as an error, check the docs and test
"$DEP_DIR/gradlew" --quiet --project-dir "$DEP_DIR" format build javadoc

# Tests: format the generated code and the tests, compile them with every warning as an error, check
# the docs of the generated code and run the tests
"$TEST_DIR/gradlew" --quiet --project-dir "$TEST_DIR" format build dokkaGenerate
