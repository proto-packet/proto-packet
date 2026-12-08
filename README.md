# ProtoPacket

ProtoPacket is a language-neutral serialization framework.

The guide is at [protopacket.com](https://protopacket.com).

## Rust

The compiler is the `packet` command, & the generated code depends on the `proto-packet` crate.

```sh
cargo install proto-packet-cli
packet compile schema model/src
cargo add --manifest-path model/Cargo.toml proto-packet
```

The code of a version of the compiler needs the same version of the `proto-packet` crate.

## Other Languages

The compiler also generates C, C++, C#, Go, Java, JavaScript, Kotlin, Python & TypeScript code,
whose runtimes are in `dep/` & aren't published yet.

```sh
packet compile --lang java --package com.example.model schema model/src/main/java
```

The `--package` is the root package in Java & Kotlin, the root namespace in C# & C++, the prefix of
the names in C, & the import path of the target folder in Go, which needs it.

## Folders

- `compile/`: the compiler, with the `packet` command in `proto-packet-cli`.
- `dep/`: the runtimes, with the `proto-packet` crate in `dep-rust/`.
- `test/`: the end-to-end tests & the benchmarks.
- `plugins/`: the editor plugins, which start the language server of the `packet` command.

## License

ProtoPacket is under the MIT license. (see `LICENSE`)
