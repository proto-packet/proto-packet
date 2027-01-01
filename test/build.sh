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

# Commands: the tests of the `packet` commands, which compile the schema for the Rust tests
PACKET="$PACKET" "$TEST_DIR/commands.sh"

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

# Language Server: Format, Lint, Document and Test, with the project valid
LSP_DIR="$TEST_DIR/test-lsp"
"$PACKET" check --deny-warnings "$LSP_DIR/project"
"$PACKET" fmt --check "$LSP_DIR/project"
cargo fmt --manifest-path "$LSP_DIR/Cargo.toml" --all
cargo clippy --manifest-path "$LSP_DIR/Cargo.toml" --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path "$LSP_DIR/Cargo.toml" --no-deps
cargo test --manifest-path "$LSP_DIR/Cargo.toml"
