#!/usr/bin/env bash
set -euo pipefail

# Parts: the arguments are the parts to build, and no arguments build every part
# - `rust` is the Rust runtime, the compiler and the end-to-end tests of the Rust code.
# - Each other part is a language, whose test project builds and tests its runtime and generated
#   code.
LANGUAGES=(c cpp csharp go java javascript kotlin python typescript)
if [[ $# == 0 ]]; then
    set -- rust "${LANGUAGES[@]}"
fi

# Folders
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DEP_RUST_DIR="$ROOT_DIR/dep/dep-rust"
COMPILE_DIR="$ROOT_DIR/compile"

# Rust: the runtime, the compiler and the end-to-end tests
build_rust() {
    # Rust Runtime: Format, Lint and Document
    cargo fmt --manifest-path "$DEP_RUST_DIR/Cargo.toml" --all
    cargo clippy --manifest-path "$DEP_RUST_DIR/Cargo.toml" --no-default-features -- -D warnings
    cargo clippy --manifest-path "$DEP_RUST_DIR/Cargo.toml" -- -D warnings
    for feature in serde json axum reqwest; do
        cargo clippy --manifest-path "$DEP_RUST_DIR/Cargo.toml" --no-default-features \
            --features "$feature" -- -D warnings
    done
    cargo clippy --manifest-path "$DEP_RUST_DIR/Cargo.toml" --all-targets --all-features \
        -- -D warnings
    RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path "$DEP_RUST_DIR/Cargo.toml" \
        --all-features --no-deps

    # Compiler: Format, Lint, Document and Test
    cargo fmt --manifest-path "$COMPILE_DIR/Cargo.toml" --all
    cargo clippy --manifest-path "$COMPILE_DIR/Cargo.toml" --workspace --all-targets -- -D warnings
    for language in rust "${LANGUAGES[@]}"; do
        cargo clippy --manifest-path "$COMPILE_DIR/Cargo.toml" -p proto-packet-gen \
            --no-default-features --features "$language" -- -D warnings
    done
    RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path "$COMPILE_DIR/Cargo.toml" \
        --workspace --no-deps
    cargo test --manifest-path "$COMPILE_DIR/Cargo.toml" --workspace

    # End-to-End Tests
    "$ROOT_DIR/test/build.sh"
}

# Language: the test project of the language, with the compiler built first
build_language() {
    cargo build --quiet --manifest-path "$COMPILE_DIR/Cargo.toml" -p proto-packet-cli
    PACKET="$COMPILE_DIR/target/debug/packet" "$ROOT_DIR/test/test-$1/build.sh"
}

for part in "$@"; do
    if [[ "$part" == rust ]]; then
        build_rust
    elif [[ " ${LANGUAGES[*]} " == *" $part "* ]]; then
        build_language "$part"
    else
        echo "expected rust or a language (${LANGUAGES[*]}): $part" >&2
        exit 1
    fi
done
