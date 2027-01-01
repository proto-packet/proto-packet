#!/usr/bin/env bash
set -euo pipefail

# Runs the Java runtime and the generated Java code on the Android device or emulator that `adb` has.
# - It needs `ANDROID_HOME`, with a platform and the build tools, and a JDK of Java 21 or newer.
# - The generated code is the checked in code of `test-java`.

# Folders
TEST_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$TEST_DIR/../.." && pwd)"
DEVICE_DIR="/data/local/tmp/proto-packet"

# Tools: the newest build tools and the newest platform
D8="$(find "$ANDROID_HOME/build-tools" -maxdepth 2 -name d8 | sort -V | tail -n 1)"
PLATFORM="$(find "$ANDROID_HOME/platforms" -maxdepth 2 -name android.jar | sort -V | tail -n 1)"
JAVAC="${JAVA_HOME:+$JAVA_HOME/bin/}javac"

# Compile: the runtime, the generated code and the test, for the oldest Android that is supported
work="$(mktemp -d)"
find "$ROOT_DIR/dep/dep-java/src/main/java" "$ROOT_DIR/test/test-java/src/main/java" \
    "$TEST_DIR/src" -name '*.java' > "$work/sources.txt"
"$JAVAC" --release 21 -d "$work/classes" "@$work/sources.txt"
(cd "$work/classes" && zip --quiet --recurse-paths ../classes.jar .)
"$D8" --min-api 26 --lib "$PLATFORM" --output "$work/test.jar" "$work/classes.jar"

# Run
echo "Android $(adb shell getprop ro.build.version.release)"
adb shell rm -rf "$DEVICE_DIR"
adb shell mkdir -p "$DEVICE_DIR"
adb push "$work/test.jar" "$ROOT_DIR/test/vectors/"*.jsonl "$DEVICE_DIR" > /dev/null
adb shell "CLASSPATH=$DEVICE_DIR/test.jar app_process / AndroidTest $DEVICE_DIR"
rm -r "$work"
