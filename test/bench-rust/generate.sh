#!/usr/bin/env bash
# Regenerates the generated code of the other formats from the schemas in `schema/`.
#
# The generated code is checked in, so this only needs to run when a schema changes. The test
# `build.sh` regenerates the ProtoPacket code. This needs:
# - `flatc`        (ex: brew install flatbuffers), of the version of the `flatbuffers` crate
# - `capnp`        (ex: brew install capnp)
# - `capnpc-rust`  (ex: cargo install capnpc), on the PATH
set -euo pipefail

BENCH_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# FlatBuffers
rm -rf "$BENCH_DIR/src/fb_gen" && mkdir -p "$BENCH_DIR/src/fb_gen"
flatc --rust --gen-object-api -o "$BENCH_DIR/src/fb_gen" "$BENCH_DIR/schema/bench.fbs"

# Cap'n Proto
rm -rf "$BENCH_DIR/src/capnp_gen" && mkdir -p "$BENCH_DIR/src/capnp_gen"
capnp compile --src-prefix="$BENCH_DIR/schema" -o "rust:$BENCH_DIR/src/capnp_gen" \
    "$BENCH_DIR/schema/bench.capnp"

cargo fmt --manifest-path "$BENCH_DIR/Cargo.toml" --all
