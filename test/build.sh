#!/usr/bin/env bash
set -euo pipefail

# Folders
TEST_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$TEST_DIR/.." && pwd)"
RUST_DIR="$TEST_DIR/test-rust"
BENCH_DIR="$TEST_DIR/bench-rust"
FUZZ_DIR="$TEST_DIR/fuzz-rust"

# Compile Schema
cargo run --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" -p proto-packet-cli -- \
    compile --serde "$TEST_DIR/schema" "$RUST_DIR/src"

# Check Schema: its only warning is the deprecated struct that a struct holds
output="$(cargo run --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" -p proto-packet-cli -- \
    check "$TEST_DIR/schema" 2>&1)"
if [[ "$(grep -c '^warning\[' <<< "$output")" != 1 || "$output" != *"warning[W_DEPRECATED]"* ]]; then
    echo "expected one W_DEPRECATED: $TEST_DIR/schema" >&2
    echo "$output" >&2
    exit 1
fi

# Target Folder: a file that didn't change keeps its modified time
stamp="$(mktemp)"
cargo run --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" -p proto-packet-cli -- \
    compile --serde "$TEST_DIR/schema" "$RUST_DIR/src"
if [[ -n "$(find "$RUST_DIR/src" -type f -newer "$stamp")" ]]; then
    echo "expected the files that didn't change to keep their modified times" >&2
    exit 1
fi
rm "$stamp"

# Target Folder: a folder with a file the compiler didn't write isn't written
target="$(mktemp -d)"
echo "fn main() {}" >"$target/main.rs"
if output="$(cargo run --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" \
    -p proto-packet-cli -- compile "$TEST_DIR/schema" "$target" 2>&1)" ||
    [[ "$output" != *"C_TARGET_NOT_GENERATED"* || ! -f "$target/main.rs" ]]; then
    echo "expected C_TARGET_NOT_GENERATED: $target" >&2
    echo "$output" >&2
    exit 1
fi
rm -r "$target"

# Format: the schema & the projects of the tests are formatted, & each case formats its input to
# its output, which stays as it is
cargo run --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" -p proto-packet-cli -- \
    fmt --check "$TEST_DIR/schema" "$TEST_DIR/warnings" "$TEST_DIR/breaking"
for case in "$TEST_DIR/format/"*/; do
    case="${case%/}"
    formatted="$(mktemp)"
    cp "$case/input.pps" "$formatted"
    cargo run --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" -p proto-packet-cli -- \
        fmt "$formatted"
    if ! diff "$case/output.pps" "$formatted" >&2; then
        echo "expected the output: $case" >&2
        exit 1
    fi
    rm "$formatted"
    cargo run --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" -p proto-packet-cli -- \
        fmt --check "$case/output.pps"
done

# Source Folder: a folder with no schema files isn't compiled
empty="$(mktemp -d)"
target="$(mktemp -d)"
if output="$(cargo run --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" \
    -p proto-packet-cli -- compile "$empty" "$target" 2>&1)" ||
    [[ "$output" != *"error[C_NO_SCHEMA_FILES]"* ]]; then
    echo "expected C_NO_SCHEMA_FILES: $empty" >&2
    echo "$output" >&2
    exit 1
fi
rm -r "$empty" "$target"

# Source Folder: a folder in the target folder isn't compiled, so it isn't cleared
target="$(mktemp -d)"
mkdir "$target/source"
echo "struct A {}" >"$target/source/a.pps"
if output="$(cargo run --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" \
    -p proto-packet-cli -- compile "$target/source" "$target" 2>&1)" ||
    [[ "$output" != *"error[C_SOURCE_IN_TARGET]"* || ! -f "$target/source/a.pps" ]]; then
    echo "expected C_SOURCE_IN_TARGET: $target" >&2
    echo "$output" >&2
    exit 1
fi
rm -r "$target"

# File Errors: a file or a folder that can't be read, written, moved or removed fails the command.
# The first argument is the error code, & the rest are the arguments of the command.
check_file_error() {
    local code="$1"
    shift
    local output
    if output="$(cargo run --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" \
        -p proto-packet-cli -- "$@" 2>&1)" || [[ "$output" != *"error[$code]"* ]]; then
        echo "expected $code: $*" >&2
        echo "$output" >&2
        exit 1
    fi
}
work="$(mktemp -d)"
mkdir "$work/source" "$work/linked"
echo "struct A {}" >"$work/source/a.pps"

# File Errors: a source folder that doesn't exist
check_file_error C_READ_FOLDER check "$work/missing"

# File Errors: a broken link to a schema file
ln -s missing.pps "$work/linked/a.pps"
check_file_error C_READ_SCHEMA_FILE check "$work/linked"

# File Errors: a file in the place of the staging folder
touch "$work/.target.packet-new"
check_file_error C_REMOVE_FILE compile "$work/source" "$work/target"
rm "$work/.target.packet-new"

# File Errors: the rest need a mode to stop them, which doesn't stop root
if [[ "$(id -u)" != 0 ]]; then
    cargo run --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" -p proto-packet-cli -- \
        compile "$work/source" "$work/target"

    # File Errors: a file of the target folder that can't be read
    chmod 000 "$work/target/lib.rs"
    check_file_error C_READ_FILE compile "$work/source" "$work/target"
    chmod 644 "$work/target/lib.rs"

    # File Errors: a target folder in a folder that can't be written
    chmod 555 "$work"
    check_file_error C_WRITE_FILE compile "$work/source" "$work/target"
    chmod 755 "$work"

    # File Errors: a dot folder of the target folder that can't be moved
    mkdir "$work/target/.keep"
    chmod 555 "$work/target/.keep"
    check_file_error C_MOVE compile "$work/source" "$work/target"

    # File Errors: the dot folder isn't removed, & a later compile moves it once it can be moved
    check_file_error C_MOVE compile "$work/source" "$work/target"
    chmod 755 "$work/.target.packet-old/.keep"
    cargo run --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" -p proto-packet-cli -- \
        compile "$work/source" "$work/target"
    if [[ ! -d "$work/target/.keep" || -e "$work/.target.packet-old" ]]; then
        echo "expected the dot folder in the target folder: $work" >&2
        exit 1
    fi
fi
rm -r "$work"

# Schema Errors: each schema file fails with the error code on its first line, & each folder is a
# project whose first schema file has the error code on its first line, & fails it when it is
# generated, checked & compiled. The first argument is the file with the code, & the rest are the
# arguments of the command.
check_error() {
    local file="$1"
    shift
    local code
    local output
    code="$(head -n 1 "$file" | sed -n 's|^// error: ||p')"
    if output="$(cargo run --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" \
        -p proto-packet-cli -- "$@" 2>&1)"; then
        echo "expected $code: $file" >&2
        exit 1
    elif [[ -z "$code" || "$output" != *"error[$code]"* ]]; then
        echo "expected $code: $file" >&2
        echo "$output" >&2
        exit 1
    fi
}
for file in "$TEST_DIR/errors/"*.pps; do
    check_error "$file" gen "$file"
done
for folder in "$TEST_DIR/errors/"*/; do
    folder="${folder%/}"
    first="$(find "$folder" -name '*.pps' | sort | head -n 1)"
    target="$(mktemp -d)"
    check_error "$first" gen "$first" --root "$folder"
    check_error "$first" check "$folder"
    check_error "$first" compile "$folder" "$target"
    rm -r "$target"
done

# Warnings: each folder is a project whose first schema file has the warning code on its first
# line, or has no warnings without one. A gen, a check & a compile print the warning, & fail with
# it when warnings are denied. The first argument is the folder, & the rest are the arguments of the
# command.
check_warnings() {
    local folder="$1"
    shift
    local code
    local output
    code="$(head -n 1 "$(find "$folder" -name '*.pps' | sort | head -n 1)" | sed -n 's|^// warning: ||p')"
    output="$(cargo run --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" \
        -p proto-packet-cli -- "$@" 2>&1 >/dev/null)"
    if [[ -n "$code" && "$output" != *"warning[$code]"* || -z "$code" && -n "$output" ]]; then
        echo "expected ${code:-no warnings}: $folder" >&2
        echo "$output" >&2
        exit 1
    fi
    if output="$(cargo run --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" \
        -p proto-packet-cli -- "$@" --deny-warnings 2>&1 >/dev/null)"; then
        if [[ -n "$code" ]]; then
            echo "expected $code denied: $folder" >&2
            exit 1
        fi
    elif [[ -z "$code" || "$output" != *"error[$code]"* ]]; then
        echo "expected ${code:-no warnings}: $folder" >&2
        echo "$output" >&2
        exit 1
    fi
}
for folder in "$TEST_DIR/warnings/"*/; do
    folder="${folder%/}"
    target="$(mktemp -d)"
    check_warnings "$folder" gen "$(find "$folder" -name '*.pps' | sort | head -n 1)" --root "$folder"
    check_warnings "$folder" check "$folder"
    check_warnings "$folder" compile "$folder" "$target"
    rm -r "$target"
done

# Breaking Changes: each case is an old & a new project, & the new one breaks the old one with the
# error code on the first line of its first schema file, or breaks nothing without one. The `args`
# file of a case has more arguments of the command.
for case in "$TEST_DIR/breaking/"*/; do
    case="${case%/}"
    code="$(head -n 1 "$(find "$case/new" -name '*.pps' | sort | head -n 1)" | sed -n 's|^// error: ||p')"
    args=()
    if [[ -f "$case/args" ]]; then
        read -r -a args < "$case/args"
    fi
    if output="$(cargo run --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" \
        -p proto-packet-cli -- breaking ${args[@]+"${args[@]}"} "$case/old" "$case/new" 2>&1)"; then
        if [[ -n "$code" ]]; then
            echo "expected $code: $case" >&2
            exit 1
        fi
    elif [[ -z "$code" || "$output" != *"error[$code]"* ]]; then
        echo "expected ${code:-no breaking change}: $case" >&2
        echo "$output" >&2
        exit 1
    fi
done

# Breaking Changes Against a Git Ref: the old project of a case is committed to a new repository,
# & the new project in its place is checked against the commit, with the removed type reported at
# its path after the ref
repo="$(mktemp -d)"
git -C "$repo" init --quiet
cp -R "$TEST_DIR/breaking/type_removed/old" "$repo/schema"
git -C "$repo" add --all
git -C "$repo" -c user.name=test -c user.email=test@example.com commit --quiet --message old
rm -r "$repo/schema"
cp -R "$TEST_DIR/breaking/type_removed/new" "$repo/schema"
if output="$(cargo run --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" \
    -p proto-packet-cli -- breaking --against HEAD "$repo/schema" 2>&1)" ||
    [[ "$output" != *"error[B_TYPE_REMOVED]"* || "$output" != *"HEAD:$repo/schema/a.pps"* ]]; then
    echo "expected B_TYPE_REMOVED against HEAD: $repo" >&2
    echo "$output" >&2
    exit 1
fi
rm -rf "$repo"

# Rust: Format, Lint, Document & Test, which records the test vectors
cargo fmt --manifest-path "$RUST_DIR/Cargo.toml" --all
cargo clippy --manifest-path "$RUST_DIR/Cargo.toml" --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path "$RUST_DIR/Cargo.toml" --no-deps
vectors="$(mktemp)"
PACKET_VECTORS="$vectors" cargo test --manifest-path "$RUST_DIR/Cargo.toml"
LC_ALL=C sort -u "$vectors" > "$TEST_DIR/vectors/encodings.jsonl"
rm "$vectors"

# Benchmarks: Generate, Format & Lint. The compiler writes a whole crate, so its two modules are
# copied into `src/`.
generated="$(mktemp -d)"
cargo run --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" -p proto-packet-cli -- \
    compile "$BENCH_DIR/schema/proto-packet" "$generated"
for module in pp_message pp_struct; do
    rm -rf "${BENCH_DIR:?}/src/$module"
    cp -R "$generated/$module" "$BENCH_DIR/src/$module"
done
rm -r "$generated"
cargo fmt --manifest-path "$BENCH_DIR/Cargo.toml" --all
cargo clippy --manifest-path "$BENCH_DIR/Cargo.toml" --all-targets -- -D warnings

# Fuzz Targets: Format, Lint & Run. Each target runs over its seeds, which needs no fuzzer.
cargo fmt --manifest-path "$FUZZ_DIR/Cargo.toml" --all
cargo clippy --manifest-path "$FUZZ_DIR/Cargo.toml" --all-targets -- -D warnings
cargo build --quiet --manifest-path "$FUZZ_DIR/Cargo.toml"
seeds="$(mktemp -d)"
"$FUZZ_DIR/seeds.sh" "$seeds"
for file in "$FUZZ_DIR/fuzz_targets/"*.rs; do
    target="$(basename "$file" .rs)"
    if ! output="$("$FUZZ_DIR/target/debug/$target" -artifact_prefix="$seeds/" \
        "$seeds/$target/"* 2>&1)"; then
        echo "expected the seeds to pass: $target" >&2
        echo "$output" >&2
        exit 1
    fi
done
rm -r "$seeds"

# Language Server: Format, Lint, Document & Test, with the compiler built & the project valid
LSP_DIR="$TEST_DIR/test-lsp"
cargo build --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" -p proto-packet-cli
cargo run --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" -p proto-packet-cli -- \
    check --deny-warnings "$LSP_DIR/project"
cargo run --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" -p proto-packet-cli -- \
    fmt --check "$LSP_DIR/project"
cargo fmt --manifest-path "$LSP_DIR/Cargo.toml" --all
cargo clippy --manifest-path "$LSP_DIR/Cargo.toml" --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path "$LSP_DIR/Cargo.toml" --no-deps
cargo test --manifest-path "$LSP_DIR/Cargo.toml"
