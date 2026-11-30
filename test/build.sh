#!/usr/bin/env bash
set -euo pipefail

# Folders
TEST_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$TEST_DIR/.." && pwd)"
RUST_DIR="$TEST_DIR/test-rust"

# Compile Schema
cargo run --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" -p proto-packet-cli -- \
    compile --serde "$TEST_DIR/schema" "$RUST_DIR/src"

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

# Rust: Format, Lint, Document & Test, which records the test vectors
cargo fmt --manifest-path "$RUST_DIR/Cargo.toml" --all
cargo clippy --manifest-path "$RUST_DIR/Cargo.toml" --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path "$RUST_DIR/Cargo.toml" --no-deps
vectors="$(mktemp)"
PACKET_VECTORS="$vectors" cargo test --manifest-path "$RUST_DIR/Cargo.toml"
LC_ALL=C sort -u "$vectors" > "$TEST_DIR/vectors/encodings.jsonl"
rm "$vectors"
