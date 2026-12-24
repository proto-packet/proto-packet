#!/usr/bin/env bash
set -euo pipefail

# Folders
CSHARP_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TEST_DIR="$(cd "$CSHARP_DIR/.." && pwd)"
ROOT_DIR="$(cd "$TEST_DIR/.." && pwd)"
RUNTIME_DIR="$ROOT_DIR/dep/dep-csharp"
ASPNETCORE_DIR="$ROOT_DIR/dep/dep-csharp-aspnetcore"
SCHEMA_DIR="$CSHARP_DIR/ProtoPacket.Test.Schema"
TESTS_DIR="$CSHARP_DIR/ProtoPacket.Test"
BENCH_DIR="$TEST_DIR/bench-csharp"
FUZZ_DIR="$TEST_DIR/fuzz-csharp"

# Compiler: `$PACKET`, or the debug build of this repo
PACKET="${PACKET:-$ROOT_DIR/compile/target/debug/packet}"

# .NET: no telemetry and no banner
export DOTNET_CLI_TELEMETRY_OPTOUT=1
export DOTNET_NOLOGO=1

# Compile Schema: the schema of every language, and the renames of C#
"$PACKET" compile --lang csharp --package ProtoPacket.Test "$TEST_DIR/schema" \
    "$SCHEMA_DIR/Generated"
"$PACKET" fmt --check "$CSHARP_DIR/renames"
"$PACKET" compile --lang csharp --package ProtoPacket.Renamed "$CSHARP_DIR/renames" \
    "$SCHEMA_DIR/Renamed"

# Compile Dependencies: each project in its own library, and another version of `core`
LINKED_DIR="$TEST_DIR/test-dependencies"
"$PACKET" compile --lang csharp "$LINKED_DIR/core/schema" "$CSHARP_DIR/dependencies/Core/Generated"
"$PACKET" compile --lang csharp "$LINKED_DIR/cards/schema" "$CSHARP_DIR/dependencies/Cards/Generated"
"$PACKET" compile --lang csharp "$LINKED_DIR/game/schema" "$CSHARP_DIR/dependencies/Game/Generated"
work="$(mktemp -d)"
cp -R "$LINKED_DIR/core/schema" "$work"
sed -i.bak "s|    units: u32;|    units: u64;|" "$work/schema/money.pps"
"$PACKET" compile --lang csharp "$work/schema" "$CSHARP_DIR/dependencies/Changed/Core/build/changed"
rm -r "$work"

# Compile Benchmarks: the schema of the Rust benchmarks
"$PACKET" compile --lang csharp --package ProtoPacket.Bench \
    "$TEST_DIR/bench-rust/schema/proto-packet" "$BENCH_DIR/Generated"

# Target Folder: a folder with a file the compiler didn't write isn't written
target="$(mktemp -d)"
echo "class Program;" >"$target/Program.cs"
if output="$("$PACKET" compile --lang csharp "$CSHARP_DIR/renames" "$target" 2>&1)" ||
    [[ "$output" != *"C_TARGET_NOT_GENERATED"* || ! -f "$target/Program.cs" ]]; then
    echo "expected C_TARGET_NOT_GENERATED: $target" >&2
    echo "$output" >&2
    exit 1
fi
rm -r "$target"

# Errors: each schema file fails with the error code on its first line, and each folder is a project
# whose first schema file has the error code on its first line, and fails it when it is generated
# and compiled. The first argument is the file with the code, and the rest are the arguments of the
# command.
check_error() {
    local file="$1"
    shift
    local code
    local output
    code="$(head -n 1 "$file" | sed -n 's|^// error: ||p')"
    if output="$("$PACKET" "$@" 2>&1)"; then
        echo "expected $code: $file" >&2
        exit 1
    elif [[ -z "$code" || "$output" != *"error[$code]"* ]]; then
        echo "expected $code: $file" >&2
        echo "$output" >&2
        exit 1
    fi
}
"$PACKET" fmt --check "$CSHARP_DIR/errors"
for file in "$CSHARP_DIR/errors/"*.pps; do
    check_error "$file" gen --lang csharp "$file"
done
for folder in "$CSHARP_DIR/errors/"*/; do
    folder="${folder%/}"
    first="$(find "$folder" -name '*.pps' | LC_ALL=C sort | head -n 1)"
    target="$(mktemp -d)"
    check_error "$first" gen --lang csharp "$first" --root "$folder"
    check_error "$first" compile --lang csharp "$folder" "$target"
    rm -r "$target"
done

# Format: the generated code is checked like the rest
dotnet format "$RUNTIME_DIR/ProtoPacket.csproj" --verify-no-changes
dotnet format "$ASPNETCORE_DIR/ProtoPacket.AspNetCore.csproj" --verify-no-changes
dotnet format "$SCHEMA_DIR/ProtoPacket.Test.Schema.csproj" --verify-no-changes --include-generated
dotnet format "$TESTS_DIR/ProtoPacket.Test.csproj" --verify-no-changes
dotnet format "$CSHARP_DIR/dependencies/Core/ProtoPacket.Test.Core.csproj" --verify-no-changes --include-generated
dotnet format "$CSHARP_DIR/dependencies/Cards/ProtoPacket.Test.Cards.csproj" --verify-no-changes --include-generated
dotnet format "$CSHARP_DIR/dependencies/Game/ProtoPacket.Test.Game.csproj" --verify-no-changes --include-generated
dotnet format "$CSHARP_DIR/dependencies/Linked/ProtoPacket.Test.Linked.csproj" --verify-no-changes
dotnet format "$BENCH_DIR/ProtoPacket.Bench.csproj" --verify-no-changes --include-generated
dotnet format "$FUZZ_DIR/ProtoPacket.Fuzz.csproj" --verify-no-changes

# Build: warnings are errors, and the analyzers are on
dotnet build --nologo "$RUNTIME_DIR/ProtoPacket.csproj"
dotnet build --nologo "$ASPNETCORE_DIR/ProtoPacket.AspNetCore.csproj"
dotnet build --nologo "$TESTS_DIR/ProtoPacket.Test.csproj"
dotnet build --nologo "$CSHARP_DIR/dependencies/Linked/ProtoPacket.Test.Linked.csproj"
dotnet format "$CSHARP_DIR/dependencies/Changed/Tests/ProtoPacket.Test.Changed.csproj" --verify-no-changes
dotnet build --nologo "$CSHARP_DIR/dependencies/Changed/Tests/ProtoPacket.Test.Changed.csproj"
dotnet build --nologo "$BENCH_DIR/ProtoPacket.Bench.csproj"
dotnet build --nologo "$FUZZ_DIR/ProtoPacket.Fuzz.csproj"

# Test
dotnet test --nologo --no-build "$TESTS_DIR/ProtoPacket.Test.csproj"
dotnet test --nologo --no-build "$CSHARP_DIR/dependencies/Linked/ProtoPacket.Test.Linked.csproj"
dotnet test --nologo --no-build "$CSHARP_DIR/dependencies/Changed/Tests/ProtoPacket.Test.Changed.csproj"

# Benchmarks: a check of every case times nothing, but it checks what each measurement reads
dotnet run --no-build --project "$BENCH_DIR/ProtoPacket.Bench.csproj" -- --check >/dev/null

# Fuzz Targets: each target runs over its seeds, which needs no fuzzer
seeds="$(mktemp -d)"
"$FUZZ_DIR/seeds.sh" "$seeds"
for target in builders decode json router services setters; do
    dotnet run --no-build --project "$FUZZ_DIR/ProtoPacket.Fuzz.csproj" -- run "$target" "$seeds/$target"
done
rm -r "$seeds"
