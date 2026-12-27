#!/usr/bin/env bash
set -euo pipefail

# Folders
TEST_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$TEST_DIR/.." && pwd)"
RUST_DIR="$TEST_DIR/test-rust"
BENCH_DIR="$TEST_DIR/bench-rust"
FUZZ_DIR="$TEST_DIR/fuzz-rust"

# Compiler: built once, and run from its target folder
cargo build --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" -p proto-packet-cli
PACKET="$ROOT_DIR/compile/target/debug/packet"

# Home: the dependencies from git are fetched to a new folder, and not to the one of the user
PACKET_HOME="$(mktemp -d)"
export PACKET_HOME

# Compile Schema
"$PACKET" compile --serde "$TEST_DIR/schema" "$RUST_DIR/src"

# Check Schema: its only warning is the deprecated struct that a struct holds
output="$("$PACKET" check "$TEST_DIR/schema" 2>&1)"
if [[ "$(grep -c '^warning\[' <<< "$output")" != 1 || "$output" != *"warning[W_DEPRECATED]"* ]]; then
    echo "expected one W_DEPRECATED: $TEST_DIR/schema" >&2
    echo "$output" >&2
    exit 1
fi

# Target Folder: nothing is written if nothing changed
stamp="$(mktemp)"
"$PACKET" compile --serde "$TEST_DIR/schema" "$RUST_DIR/src"
if [[ -n "$(find "$RUST_DIR/src" -newer "$stamp")" ]]; then
    echo "expected nothing to be written: $RUST_DIR/src" >&2
    exit 1
fi
rm "$stamp"

# Target Folder: a file that changed is written, one that didn't keeps its modified time, and a file
# or a folder of an earlier compile is removed
target="$(mktemp -d)"
"$PACKET" compile "$TEST_DIR/wide" "$target"
stamp="$(mktemp)"
changed="$(find "$target" -type f -name "*.rs" | sort | head -n 1)"
cp "$changed" "$target/earlier.rs"
mkdir "$target/earlier"
echo "// changed" >>"$changed"
"$PACKET" compile "$TEST_DIR/wide" "$target"
if [[ "$(find "$target" -type f -newer "$stamp")" != "$changed" ||
    "$(tail -n 1 "$changed")" == "// changed" || -e "$target/earlier.rs" ||
    -e "$target/earlier" ]]; then
    echo "expected only the file that changed to be written: $changed" >&2
    exit 1
fi
rm -r "$target" "$stamp"

# Target Folder: a folder with a file the compiler didn't write isn't written
target="$(mktemp -d)"
echo "fn main() {}" >"$target/main.rs"
if output="$("$PACKET" compile "$TEST_DIR/schema" "$target" 2>&1)" ||
    [[ "$output" != *"C_TARGET_NOT_GENERATED"* || ! -f "$target/main.rs" ]]; then
    echo "expected C_TARGET_NOT_GENERATED: $target" >&2
    echo "$output" >&2
    exit 1
fi
rm -r "$target"

# Format: the schema and the projects of the tests are formatted, and each case formats its input to
# its output, which stays as it is
"$PACKET" fmt --check "$TEST_DIR/schema" "$TEST_DIR/wide" "$TEST_DIR/warnings" \
    "$TEST_DIR/breaking"
for case in "$TEST_DIR/format/"*/; do
    case="${case%/}"
    formatted="$(mktemp)"
    cp "$case/input.pps" "$formatted"
    "$PACKET" fmt "$formatted"
    if ! diff "$case/output.pps" "$formatted" >&2; then
        echo "expected the output: $case" >&2
        exit 1
    fi
    rm "$formatted"
    "$PACKET" fmt --check "$case/output.pps"
done

# Source Folder: a folder with no schema files isn't compiled
empty="$(mktemp -d)"
target="$(mktemp -d)"
if output="$("$PACKET" compile "$empty" "$target" 2>&1)" ||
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
if output="$("$PACKET" compile "$target/source" "$target" 2>&1)" ||
    [[ "$output" != *"error[C_SOURCE_IN_TARGET]"* || ! -f "$target/source/a.pps" ]]; then
    echo "expected C_SOURCE_IN_TARGET: $target" >&2
    echo "$output" >&2
    exit 1
fi
rm -r "$target"

# File Errors: a file or a folder that can't be read, written, moved or removed fails the command.
# The first argument is the error code, and the rest are the arguments of the command.
check_file_error() {
    local code="$1"
    shift
    local output
    if output="$("$PACKET" "$@" 2>&1)" || [[ "$output" != *"error[$code]"* ]]; then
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

# File Errors: a file in the place of the old folder
mkdir "$work/target"
touch "$work/.target.packet-old"
check_file_error C_REMOVE_FILE compile "$work/source" "$work/target"
rm "$work/.target.packet-old"
rmdir "$work/target"

# Invalid --package and --serde-feature options are rejected.
check_file_error CLI_INVALID_OPTION gen --lang c --package ../evil "$work/source/a.pps"
check_file_error CLI_INVALID_OPTION gen --lang java --package foo/../../../evil "$work/source/a.pps"
check_file_error CLI_INVALID_OPTION gen --lang kotlin --package ../evil "$work/source/a.pps"
check_file_error CLI_INVALID_OPTION gen --lang csharp --package Bad..Name "$work/source/a.pps"
check_file_error CLI_INVALID_OPTION gen --lang go --package ../evil "$work/source/a.pps"
check_file_error CLI_INVALID_OPTION gen --lang python --package ../evil "$work/source/a.pps"
check_file_error CLI_INVALID_OPTION gen --lang typescript --package ../evil "$work/source/a.pps"
check_file_error CLI_INVALID_OPTION gen --lang javascript --package ../evil "$work/source/a.pps"
check_file_error CLI_INVALID_OPTION gen --lang rust --serde-feature 'bad"quote' "$work/source/a.pps"
check_file_error CLI_UNUSED_OPTION gen --lang go --package example.com/p --serde-feature serde "$work/source/a.pps"
check_file_error CLI_UNUSED_OPTION gen --lang javascript --json-types "$work/source/a.pps"

# Packages: the package is the one in the config file, unless the command has one
printf 'packages:\n  go: example.com/p\n  java: com.example\n' >"$work/source/packet.yml"
"$PACKET" check --lang go "$work/source"
for package in com.example com.other; do
    args=(--lang java --root "$work/source")
    if [[ "$package" != com.example ]]; then
        args+=(--package "$package")
    fi
    if [[ "$("$PACKET" gen "${args[@]}" "$work/source/a.pps")" != *"package $package.a;"* ]]; then
        echo "expected the package $package: $work/source" >&2
        exit 1
    fi
done
rm "$work/source/packet.yml"
check_file_error CLI_MISSING_OPTION check --lang go "$work/source"

# File Errors: the rest need a mode to stop them, which doesn't stop root
if [[ "$(id -u)" != 0 ]]; then
    "$PACKET" compile "$work/source" "$work/target"

    # File Errors: a file of the target folder that can't be read
    chmod 000 "$work/target/lib.rs"
    check_file_error C_READ_FILE compile "$work/source" "$work/target"
    chmod 644 "$work/target/lib.rs"

    # File Errors: a target folder in a folder that can't be written, which only a change needs
    chmod 555 "$work"
    "$PACKET" compile "$work/source" "$work/target"
    echo "struct B {}" >"$work/source/b.pps"
    check_file_error C_WRITE_FILE compile "$work/source" "$work/target"
    chmod 755 "$work"

    # File Errors: a dot folder of the target folder that can't be moved
    mkdir "$work/target/.keep"
    chmod 555 "$work/target/.keep"
    check_file_error C_MOVE compile "$work/source" "$work/target"

    # File Errors: the dot folder isn't removed, and a later compile moves it once it can be moved
    check_file_error C_MOVE compile "$work/source" "$work/target"
    chmod 755 "$work/.target.packet-old/.keep"
    "$PACKET" compile "$work/source" "$work/target"
    if [[ ! -d "$work/target/.keep" || -e "$work/.target.packet-old" ]]; then
        echo "expected the dot folder in the target folder: $work" >&2
        exit 1
    fi
fi
rm -r "$work"

# First Schema File: the first file of a project folder in byte order, the same on every platform
first_schema_file() {
    find "$1" -name '*.pps' | LC_ALL=C sort | head -n 1
}

# Schema Errors: each schema file fails with the error code on its first line, and each folder is a
# project whose first schema file has the error code on its first line, and fails it when it is
# generated, checked and compiled. The first argument is the file with the code, and the rest are
# the arguments of the command.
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
for file in "$TEST_DIR/errors/"*.pps; do
    check_error "$file" gen "$file"
done
for folder in "$TEST_DIR/errors/"*/; do
    folder="${folder%/}"
    first="$(first_schema_file "$folder")"
    target="$(mktemp -d)"
    check_error "$first" gen "$first" --root "$folder"
    check_error "$first" check "$folder"
    check_error "$first" compile "$folder" "$target"
    rm -r "$target"
done

# Warnings: each folder is a project whose first schema file has the warning code on its first
# line, or has no warnings without one. A gen, a check and a compile print the warning, and fail
# with it when warnings are denied. The first argument is the folder, and the rest are the arguments
# of the command.
check_warnings() {
    local folder="$1"
    shift
    local code
    local output
    code="$(head -n 1 "$(first_schema_file "$folder")" | sed -n 's|^// warning: ||p')"
    output="$("$PACKET" "$@" 2>&1 >/dev/null)"
    if [[ -n "$code" && "$output" != *"warning[$code]"* || -z "$code" && -n "$output" ]]; then
        echo "expected ${code:-no warnings}: $folder" >&2
        echo "$output" >&2
        exit 1
    fi
    if output="$("$PACKET" "$@" --deny-warnings 2>&1 >/dev/null)"; then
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
    check_warnings "$folder" gen "$(first_schema_file "$folder")" --root "$folder"
    check_warnings "$folder" check "$folder"
    check_warnings "$folder" compile "$folder" "$target"
    rm -r "$target"
done

# Breaking Changes: each case is an old and a new project, and the new one breaks the old one with
# the error code on the first line of its first schema file, or breaks nothing without one. The
# `args` file of a case has more arguments of the command.
for case in "$TEST_DIR/breaking/"*/; do
    case="${case%/}"
    code="$(head -n 1 "$(first_schema_file "$case/new")" | sed -n 's|^// error: ||p')"
    args=()
    if [[ -f "$case/args" ]]; then
        read -r -a args < "$case/args"
    fi
    if output="$("$PACKET" breaking ${args[@]+"${args[@]}"} "$case/old" "$case/new" 2>&1)"
    then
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
# and the new project in its place is checked against the commit, with the removed type reported at
# its path after the ref
repo="$(mktemp -d)"
git -C "$repo" init --quiet
cp -R "$TEST_DIR/breaking/type_removed/old" "$repo/schema"
git -C "$repo" add --all
git -C "$repo" -c user.name=test -c user.email=test@example.com commit --quiet --message old
rm -r "$repo/schema"
cp -R "$TEST_DIR/breaking/type_removed/new" "$repo/schema"
if output="$("$PACKET" breaking --against HEAD "$repo/schema" 2>&1)" ||
    [[ "$output" != *"error[B_TYPE_REMOVED]"* || "$output" != *"HEAD:$repo/schema/a.pps"* ]]; then
    echo "expected B_TYPE_REMOVED against HEAD: $repo" >&2
    echo "$output" >&2
    exit 1
fi
# Breaking Changes Against a Git Ref: a ref starting with `-` is not parsed as a git option
if output="$("$PACKET" breaking --against=--full-tree "$repo/schema" 2>&1)" ||
    [[ "$output" != *"error[CLI_GIT]"* ]]; then
    echo "expected CLI_GIT for option-like ref: $repo" >&2
    echo "$output" >&2
    exit 1
fi
rm -rf "$repo"

# Breaking Changes Against a Git Ref: a dependency in the repository is read at the ref too, so the
# old project links with a type that the dependency has no more
repo="$(mktemp -d)"
git -C "$repo" init --quiet
mkdir "$repo/core" "$repo/app"
echo "struct Old {}" >"$repo/core/b.pps"
printf 'dependencies:\n  - mod: core\n    from:\n      path: ../core\n' >"$repo/app/packet.yml"
printf 'import core.b.Old;\n\nstruct A {\n    b: Old;\n}\n' >"$repo/app/a.pps"
git -C "$repo" add --all
git -C "$repo" -c user.name=test -c user.email=test@example.com commit --quiet --message old
"$PACKET" breaking --against HEAD "$repo/app"
echo "struct New {}" >"$repo/core/b.pps"
printf 'import core.b.New;\n\nstruct A {\n    b: New;\n}\n' >"$repo/app/a.pps"
if output="$("$PACKET" breaking --against HEAD "$repo/app" 2>&1)" ||
    [[ "$output" != *"error[B_STRUCT_CHANGED]"* ]]; then
    echo "expected B_STRUCT_CHANGED against HEAD: $repo" >&2
    echo "$output" >&2
    exit 1
fi
rm -rf "$repo"

# Dependencies: each project is compiled on its own, and the tests use the crates of all of them
LINKED_DIR="$TEST_DIR/test-dependencies"
for project in core cards game; do
    "$PACKET" check --deny-warnings "$LINKED_DIR/$project/schema"
    "$PACKET" fmt --check "$LINKED_DIR/$project/schema"
    "$PACKET" compile --serde "$LINKED_DIR/$project/schema" "$LINKED_DIR/$project/src"
done
cargo fmt --manifest-path "$LINKED_DIR/Cargo.toml" --all
cargo clippy --manifest-path "$LINKED_DIR/Cargo.toml" --workspace --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path "$LINKED_DIR/Cargo.toml" --workspace --no-deps
cargo test --manifest-path "$LINKED_DIR/Cargo.toml" --workspace

# Dependencies: a crate doesn't compile with a dependency from another version of its schema
work="$(mktemp -d)"
cp -R "$LINKED_DIR/Cargo.toml" "$LINKED_DIR/Cargo.lock" "$LINKED_DIR/core" "$LINKED_DIR/cards" \
    "$LINKED_DIR/game" "$work"
sed -i.bak "s|path = \"../../dep|path = \"$ROOT_DIR/dep|; s|\"built\", ||" "$work/Cargo.toml"
sed -i.bak "s|    units: u32;|    units: u64;|" "$work/core/schema/money.pps"
"$PACKET" compile --serde "$work/core/schema" "$work/core/src"
if output="$(CARGO_TARGET_DIR="$LINKED_DIR/target" cargo check --offline \
    --manifest-path "$work/Cargo.toml" -p proto-packet-test-cards 2>&1)" ||
    [[ "$output" != *'`money.money.Amount` is from another version of its schema'* ]]; then
    echo "expected the crate to need the same version of its dependency: $work" >&2
    echo "$output" >&2
    exit 1
fi
rm -r "$work"

# Dependencies: changing a plain struct to a same-size non-plain struct also fails to compile
work="$(mktemp -d)"
cp -R "$LINKED_DIR/Cargo.toml" "$LINKED_DIR/Cargo.lock" "$LINKED_DIR/core" "$LINKED_DIR/cards" \
    "$LINKED_DIR/game" "$work"
sed -i.bak "s|path = \"../../dep|path = \"$ROOT_DIR/dep|; s|\"built\", ||" "$work/Cargo.toml"
printf 'import money.Currency;\n\n' >"$work/core/schema/shapes.pps.tmp"
sed 's|    y: u32;|    c: Currency;\n    y: u16;|' "$work/core/schema/shapes.pps" \
    >>"$work/core/schema/shapes.pps.tmp"
mv "$work/core/schema/shapes.pps.tmp" "$work/core/schema/shapes.pps"
"$PACKET" compile --serde "$work/core/schema" "$work/core/src"
if output="$(CARGO_TARGET_DIR="$LINKED_DIR/target" cargo check --offline \
    --manifest-path "$work/Cargo.toml" -p proto-packet-test-game 2>&1)" ||
    [[ "$output" != *'`core.shapes.Point` is from another version of its schema'* ]]; then
    echo "expected the crate to reject a non-plain replacement of Point: $work" >&2
    echo "$output" >&2
    exit 1
fi
rm -r "$work"

# Build Script: a build with no changes compiles nothing, and a change of the schema of a dependency
# compiles the crate again, which then needs the same version of the dependency
work="$(mktemp -d)"
cp -R "$LINKED_DIR/Cargo.toml" "$LINKED_DIR/Cargo.lock" "$LINKED_DIR/core" "$LINKED_DIR/built" "$work"
sed -i.bak "s|path = \"../../dep|path = \"$ROOT_DIR/dep|; s|\"cards\", ||; s|, \"game\"||" \
    "$work/Cargo.toml"
sed -i.bak "s|path = \"../../../compile|path = \"$ROOT_DIR/compile|" "$work/built/Cargo.toml"
check_built() {
    CARGO_TARGET_DIR="$LINKED_DIR/target" cargo check --offline \
        --manifest-path "$work/Cargo.toml" -p proto-packet-test-built 2>&1
}
check_built
if output="$(check_built)" && [[ "$output" == *"Compiling"* || "$output" == *"Checking"* ]]; then
    echo "expected nothing to be compiled: $work" >&2
    echo "$output" >&2
    exit 1
fi
sed -i.bak "s|    units: u32;|    units: u64;|" "$work/core/schema/money.pps"
if output="$(check_built)" ||
    [[ "$output" != *'`money.money.Amount` is from another version of its schema'* ]]; then
    echo "expected the changed dependency to compile the crate again: $work" >&2
    echo "$output" >&2
    exit 1
fi

# Build Script: an error in a schema file fails the build with its report
echo "struct Coupon { a: Missing; }" >"$work/built/schema/coupon.pps"
if output="$(check_built)" || [[ "$output" != *"error[L_UNRESOLVED_TYPE]"* ]]; then
    echo "expected L_UNRESOLVED_TYPE: $work" >&2
    echo "$output" >&2
    exit 1
fi
rm -r "$work"

# Dependencies: every language checks the project with dependencies
for language in c cpp csharp go java javascript kotlin python rust typescript; do
    "$PACKET" check --lang "$language" "$LINKED_DIR/game/schema"
done

# Git Dependencies: each tag and the hash of a commit has its own type, which the project uses. The
# arguments of `write_config` are the lines of where the dependency is from.
work="$(mktemp -d)"
repo="$work/repo"
commit() {
    git -C "$repo" add --all
    git -C "$repo" -c user.name=test -c user.email=test@example.com commit --quiet --message "$1"
}
write_config() {
    printf 'dependencies:\n  - mod: core\n    from:\n' >"$work/app/packet.yml"
    printf '      %s\n' "$@" >>"$work/app/packet.yml"
}
use_type() {
    printf 'import core.b.%s;\n\nstruct A {\n    b: %s;\n}\n' "$1" "$1" >"$work/app/a.pps"
}
mkdir -p "$repo/schema" "$repo/shared" "$work/app"
git -C "$repo" init --quiet
echo "struct Shared {}" >"$repo/shared/c.pps"
echo "not a schema file" >"$repo/schema/README.md"
printf 'dependencies:\n  - mod: shared\n    from:\n      path: ../shared\n' \
    >"$repo/schema/packet.yml"
printf 'import shared.c.Shared;\n\nstruct Old {\n    c: Shared;\n}\n' >"$repo/schema/b.pps"
commit old
git -C "$repo" -c user.name=test -c user.email=test@example.com tag --annotate --message old v1/old
echo "struct New {}" >"$repo/schema/b.pps"
commit new
git -C "$repo" tag v2
echo "struct Newest {}" >"$repo/schema/b.pps"
commit newest
rev="$(git -C "$repo" rev-parse HEAD)"
printf 'dependencies:\n  - mod: app\n    from:\n      path: ../../app\n' >"$repo/schema/packet.yml"
commit outside
git -C "$repo" tag outside

use_type Old
write_config "git: file://$repo" "tag: v1/old" "root: schema"
"$PACKET" check "$work/app"
use_type Newest
write_config "git: file://$repo" "rev: $rev" "root: schema"
"$PACKET" check "$work/app"

# Git Dependencies: a git hook has variables of its repository, whose index stays as it is
use_type New
write_config "git: file://$repo" "tag: v2" "root: schema"
cp "$repo/.git/index" "$work/index"
GIT_DIR="$repo/.git" GIT_INDEX_FILE="$repo/.git/index" "$PACKET" check "$work/app"
cmp "$work/index" "$repo/.git/index"

# Git Dependencies: only the files of projects are fetched
if [[ -n "$(find "$PACKET_HOME" -type f ! -name '*.pps' ! -name packet.yml)" ]]; then
    echo "expected only the files of projects: $PACKET_HOME" >&2
    exit 1
fi

# Git Dependencies: a version, a folder or a path that the repository doesn't have
write_config "git: file://$repo" "tag: v3" "root: schema"
check_file_error C_FETCH_DEPENDENCY check "$work/app"
write_config "git: file://$repo" "tag: v2" "root: missing"
check_file_error C_MISSING_DEPENDENCY check "$work/app"
write_config "git: file://$repo" "tag: outside" "root: schema"
check_file_error C_DEPENDENCY_OUTSIDE_REPOSITORY check "$work/app"

# Git Dependencies: a URL can't name a helper program of git
write_config "git: ext::true" "tag: v2"
check_file_error C_FETCH_DEPENDENCY check "$work/app"

# Git Dependencies: the project at a git ref has the version that its config file had
git -C "$work/app" init --quiet
use_type Old
write_config "git: file://$repo" "tag: v1/old" "root: schema"
git -C "$work/app" add --all
git -C "$work/app" -c user.name=test -c user.email=test@example.com commit --quiet --message old
use_type New
write_config "git: file://$repo" "tag: v2" "root: schema"
check_file_error B_STRUCT_CHANGED breaking --against HEAD "$work/app"

# Git Dependencies: a version that was fetched needs no repository
mv "$repo" "$work/gone"
"$PACKET" check "$work/app"
rm -rf "$work"

# Rust: Format, Lint, Document and Test, which records the test vectors
cargo fmt --manifest-path "$RUST_DIR/Cargo.toml" --all
cargo clippy --manifest-path "$RUST_DIR/Cargo.toml" --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path "$RUST_DIR/Cargo.toml" --no-deps
vectors="$(mktemp)"
PACKET_VECTORS="$vectors" cargo test --manifest-path "$RUST_DIR/Cargo.toml"
LC_ALL=C sort -u "$vectors" > "$TEST_DIR/vectors/encodings.jsonl"
rm "$vectors"

# Rust Non-Serde, Writerless and Feature-Gated Serde Codegen Checks
check_rust_codegen_modes() {
    local work="$1"
    mkdir -p "$work/no-serde/src" "$work/no-writers/src" "$work/cfg-serde/src"
    "$PACKET" compile "$TEST_DIR/schema" "$work/no-serde/src"
    cat >"$work/no-serde/Cargo.toml" <<EOF
[package]
name = "proto-packet-test-no-serde"
version = "0.0.0"
edition = "2024"
publish = false

[dependencies]
proto-packet = { path = "$ROOT_DIR/dep/dep-rust" }
EOF
    cp "$RUST_DIR/Cargo.lock" "$work/no-serde/Cargo.lock"
    CARGO_TARGET_DIR="$RUST_DIR/target" cargo clippy --offline \
        --manifest-path "$work/no-serde/Cargo.toml" -- -D warnings

    # The writers are left out by the config file of the project, which also turns on serde
    cp -R "$TEST_DIR/schema" "$work/schema"
    printf 'rust:\n  serde: true\n  writers: false\n' >"$work/schema/packet.yml"
    "$PACKET" compile "$work/schema" "$work/no-writers/src"
    if [[ -n "$(find "$work/no-writers/src" -name '*_buf.rs' -o -name '*_builder.rs')" ]]; then
        echo "expected no writers: $work/no-writers/src" >&2
        exit 1
    fi
    cat >"$work/no-writers/Cargo.toml" <<EOF
[package]
name = "proto-packet-test-no-writers"
version = "0.0.0"
edition = "2024"
publish = false

[dependencies]
proto-packet = { path = "$ROOT_DIR/dep/dep-rust", features = ["serde"] }
EOF
    cp "$RUST_DIR/Cargo.lock" "$work/no-writers/Cargo.lock"
    CARGO_TARGET_DIR="$RUST_DIR/target" cargo clippy --offline \
        --manifest-path "$work/no-writers/Cargo.toml" -- -D warnings

    "$PACKET" compile --serde-feature serde "$TEST_DIR/schema" "$work/cfg-serde/src"
    cat >"$work/cfg-serde/Cargo.toml" <<EOF
[package]
name = "proto-packet-test-cfg-serde"
version = "0.0.0"
edition = "2024"
publish = false

[features]
serde = ["proto-packet/serde"]

[dependencies]
proto-packet = { path = "$ROOT_DIR/dep/dep-rust" }
EOF
    cp "$RUST_DIR/Cargo.lock" "$work/cfg-serde/Cargo.lock"
    CARGO_TARGET_DIR="$RUST_DIR/target" cargo clippy --offline \
        --manifest-path "$work/cfg-serde/Cargo.toml" -- -D warnings
    CARGO_TARGET_DIR="$RUST_DIR/target" cargo clippy --offline \
        --manifest-path "$work/cfg-serde/Cargo.toml" --features serde -- -D warnings
}
codegen_work="$(mktemp -d)"
check_rust_codegen_modes "$codegen_work"
rm -r "$codegen_work"

# Benchmarks: Generate, Format and Lint. The compiler writes a whole crate, so its two modules are
# copied into `src/`.
generated="$(mktemp -d)"
"$PACKET" compile "$BENCH_DIR/schema/proto-packet" "$generated"
for module in pp_message pp_struct; do
    rm -rf "${BENCH_DIR:?}/src/$module"
    cp -R "$generated/$module" "$BENCH_DIR/src/$module"
done
rm -r "$generated"
cargo fmt --manifest-path "$BENCH_DIR/Cargo.toml" --all
cargo clippy --manifest-path "$BENCH_DIR/Cargo.toml" --all-targets -- -D warnings
# A quick run of the benchmarks times nothing well, but it checks what every format reads.
cargo build --quiet --manifest-path "$BENCH_DIR/Cargo.toml"
bench="$BENCH_DIR/target/debug/proto-packet-bench"
"$bench" --quick --runs 1 > /dev/null
for report in --build --sparse --compress --setters --experiments; do
    "$bench" --quick "$report" > /dev/null
done

# Fuzz Targets: Format, Lint and Run. Each target runs over its seeds, which needs no fuzzer.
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

# Codec: Format, Lint, Document and Test
CODEC_DIR="$TEST_DIR/test-codec"
cargo fmt --manifest-path "$CODEC_DIR/Cargo.toml" --all
cargo clippy --manifest-path "$CODEC_DIR/Cargo.toml" --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path "$CODEC_DIR/Cargo.toml" --no-deps
cargo test --manifest-path "$CODEC_DIR/Cargo.toml"

# Codec Commands: a value encodes to a file and decodes back, from the file and the standard input
value="$(mktemp)"
json='{"x":1,"y":2}'
"$PACKET" encode "$TEST_DIR/schema" structs.nested.Point <<< "$json" > "$value"
for decoded in "$("$PACKET" decode "$TEST_DIR/schema" structs.nested.Point "$value")" \
    "$("$PACKET" decode "$TEST_DIR/schema" structs.nested.Point < "$value")"; do
    if [[ "$decoded" != "$json" || "$(xxd -p "$value")" != 0100000002000000 ]]; then
        echo "expected the value to decode to its JSON: $decoded" >&2
        exit 1
    fi
done

# Codec Commands: each fails with its error
check_value_error() {
    local code="$1"
    shift
    if output="$("$PACKET" "$@" 2>&1)" || [[ "$output" != *"error[$code]"* ]]; then
        echo "expected $code: packet $*" >&2
        echo "$output" >&2
        exit 1
    fi
}
check_value_error CLI_INVALID_TYPE decode "$TEST_DIR/schema" nested.Point "$value"
check_value_error CLI_READ_VALUE decode "$TEST_DIR/schema" structs.nested.Point "$value.missing"
check_value_error CLI_DECODE_VALUE decode "$TEST_DIR/schema" u16 "$value"
check_value_error CLI_ENCODE_VALUE encode "$TEST_DIR/schema" u16 <<< "-1"
rm "$value"

# Language Server: Format, Lint, Document and Test, with the project valid
LSP_DIR="$TEST_DIR/test-lsp"
"$PACKET" check --deny-warnings "$LSP_DIR/project"
"$PACKET" fmt --check "$LSP_DIR/project"
cargo fmt --manifest-path "$LSP_DIR/Cargo.toml" --all
cargo clippy --manifest-path "$LSP_DIR/Cargo.toml" --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path "$LSP_DIR/Cargo.toml" --no-deps
cargo test --manifest-path "$LSP_DIR/Cargo.toml"

rm -r "$PACKET_HOME"
