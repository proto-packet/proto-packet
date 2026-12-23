#!/usr/bin/env bash
set -euo pipefail

# Folders: the plugin is built against the IDE at the argument, or RustRover where macOS has it
PLUGIN_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
IDE_DIR="${1:-/Applications/RustRover.app}"

# Build and Verify: with the Java inside the IDE, or else the Java of `JAVA_HOME` and a downloaded
# IDE
if [[ -d "$IDE_DIR" ]]; then
    JAVA_HOME="$IDE_DIR/Contents/jbr/Contents/Home" "$PLUGIN_DIR/gradlew" \
        --project-dir "$PLUGIN_DIR" -Pide="$IDE_DIR" buildPlugin verifyPlugin
else
    "$PLUGIN_DIR/gradlew" --project-dir "$PLUGIN_DIR" buildPlugin verifyPlugin
fi
