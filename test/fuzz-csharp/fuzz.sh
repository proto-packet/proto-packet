#!/usr/bin/env bash
set -euo pipefail

# Folders
FUZZ_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CORPUS_DIR="$FUZZ_DIR/corpus"
ARTIFACTS_DIR="$FUZZ_DIR/artifacts"

# Arguments: the target, then the seconds to fuzz for
target="${1:?usage: fuzz.sh <target> [seconds]}"
seconds="${2:-300}"

# .NET: no telemetry and no banner
export DOTNET_CLI_TELEMETRY_OPTOUT=1
export DOTNET_NOLOGO=1

# Seeds: written to the corpus of each target
"$FUZZ_DIR/seeds.sh" "$CORPUS_DIR"

# Build: a release build in a new folder, whose runtime and generated code count their branches
build="$(mktemp -d)"
dotnet build --nologo --configuration Release --output "$build" "$FUZZ_DIR/ProtoPacket.Fuzz.csproj"
dotnet "$build/ProtoPacket.Fuzz.dll" instrument "$build/ProtoPacket.dll" \
    "$build/ProtoPacket.Test.Schema.dll"

# Fuzz
dotnet "$build/ProtoPacket.Fuzz.dll" fuzz "$target" "$seconds" "$CORPUS_DIR/$target" \
    "$ARTIFACTS_DIR/$target"
