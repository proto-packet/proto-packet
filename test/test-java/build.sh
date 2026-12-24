#!/usr/bin/env bash
set -euo pipefail

# Folders
TEST_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$TEST_DIR/../.." && pwd)"
DEP_DIR="$ROOT_DIR/dep/dep-java"
BENCH_DIR="$ROOT_DIR/test/bench-java"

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

# Generate: the code of the projects that depend on each other, in the package of each
LINKED_DIR="$ROOT_DIR/test/test-dependencies"
for project in core cards game; do
    "$PACKET" compile --lang java "$LINKED_DIR/$project/schema" \
        "$TEST_DIR/dependencies/$project/src/main/java"
done

# Generate: the code of another version of a dependency, which the code of the others doesn't load
work="$(mktemp -d)"
cp -R "$LINKED_DIR/core/schema" "$work"
sed -i.bak "s|    units: u32;|    units: u64;|" "$work/schema/money.pps"
"$PACKET" compile --lang java "$work/schema" "$TEST_DIR/dependencies/changed/build/changed"
rm -r "$work"

# Generate: the code of the schema of the Rust benchmarks
"$PACKET" compile --lang java --package io.github.protopacket.bench \
    "$ROOT_DIR/test/bench-rust/schema/proto-packet" "$BENCH_DIR/src/generated/java"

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

# Project Errors: the first schema file of each project has the error code on its first line
for project in "$TEST_DIR/errors/"*/; do
    file="$(find "$project" -name '*.pps' | sort | head -n 1)"
    code="$(head -n 1 "$file" | sed -n 's|^// error: ||p')"
    if output="$("$PACKET" check --lang java "$project" 2>&1)" ||
        [[ -z "$code" || "$output" != *"error[$code]"* ]]; then
        echo "expected ${code:-an error code}: $project" >&2
        echo "$output" >&2
        exit 1
    fi
done

# Runtime: format, compile with every lint as an error, check the docs and test
"$DEP_DIR/gradlew" --quiet --project-dir "$DEP_DIR" format build javadoc

# Wide Types: the formatter of the tests checks their generated code too
"$PACKET" compile --lang java --package wide "$ROOT_DIR/test/wide" "$TEST_DIR/build/wide"

# Tests: format the tests, check that the formatter leaves the generated code as it is, compile
# them with every lint as an error, check the docs of the generated code and run the tests
"$TEST_DIR/gradlew" --quiet --project-dir "$TEST_DIR" format checkFormat build javadoc

# Benchmarks: format them, check the format of the generated code and compile them, then check every
# case, which times nothing but checks what each measurement reads
"$TEST_DIR/gradlew" --quiet --project-dir "$BENCH_DIR" format checkFormat build
"$TEST_DIR/gradlew" --quiet --project-dir "$BENCH_DIR" run --args=--check > /dev/null
