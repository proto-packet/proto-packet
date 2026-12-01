#!/usr/bin/env bash
# Regenerates the generated code of every format from the schemas in `schema/`.
#
# The generated code is checked in, so this only needs to run when a schema changes. It needs:
# - `flatc`        (ex: brew install flatbuffers), of the version of the `flatbuffers` crate
# - `capnp`        (ex: brew install capnp)
# - `capnpc-rust`  (ex: cargo install capnpc), on the PATH
set -euo pipefail

BENCH_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$BENCH_DIR/../.." && pwd)"
WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/proto-packet-bench.XXXXXX")"
trap 'rm -rf "$WORK_DIR"' EXIT

# ProtoPacket: the compiler writes a whole crate, so its two modules are copied into `src/`.
cargo run --quiet --manifest-path "$ROOT_DIR/compile/Cargo.toml" -p proto-packet-cli -- \
    compile "$BENCH_DIR/schema/proto-packet" "$WORK_DIR/proto-packet"
for module in pp_message pp_struct; do
    rm -rf "$BENCH_DIR/src/$module"
    cp -R "$WORK_DIR/proto-packet/$module" "$BENCH_DIR/src/$module"
done

# FlatBuffers
rm -rf "$BENCH_DIR/src/fb_gen" && mkdir -p "$BENCH_DIR/src/fb_gen"
flatc --rust --gen-object-api -o "$BENCH_DIR/src/fb_gen" "$BENCH_DIR/schema/bench.fbs"

# Cap'n Proto
rm -rf "$BENCH_DIR/src/capnp_gen" && mkdir -p "$BENCH_DIR/src/capnp_gen"
capnp compile --src-prefix="$BENCH_DIR/schema" -o "rust:$BENCH_DIR/src/capnp_gen" \
    "$BENCH_DIR/schema/bench.capnp"

cargo fmt --manifest-path "$BENCH_DIR/Cargo.toml" --all
