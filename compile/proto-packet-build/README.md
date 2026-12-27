# proto-packet-build

[![Crates.io](https://img.shields.io/crates/v/proto-packet-build.svg)](https://crates.io/crates/proto-packet-build)
[![Docs.rs](https://docs.rs/proto-packet-build/badge.svg)](https://docs.rs/proto-packet-build)
[![License: MIT](https://img.shields.io/crates/l/proto-packet-build.svg)](https://opensource.org/licenses/MIT)

This library compiles ProtoPacket schemas in the build script of a crate, so its generated code isn't
checked in and is never out of date.

```toml
[dependencies]
proto-packet = "0.5.0"

[build-dependencies]
proto-packet-build = "0.5.0"
```

The `build.rs` file compiles the project in the `schema/` folder of the crate.

```rust,ignore
fn main() {
    proto_packet_build::compile("schema");
}
```

The `src/lib.rs` file includes the generated code, which must be in the root of the crate.

```rust,ignore
proto_packet::include_schema!();
```

- The `rust` options in the `packet.yml` file of the project are the options of the code. (ex: `serde`)
- The build script runs again when a schema file changes, or one of a dependency from a `path`.
- An error in a schema file fails the build, and a warning is a warning of the build.
