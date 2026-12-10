# ProtoPacket

ProtoPacket is a language-neutral serialization framework.

The guide is at [protopacket.com](https://protopacket.com).

## Languages

The compiler is the `packet` command. It generates C, C++, C#, Go, Java, JavaScript, Kotlin,
Python, Rust & TypeScript code, & the code of each language depends on its runtime in `dep/`.

```sh
cargo install proto-packet-cli
packet compile --lang java --package com.example.model schema model/src/main/java
```

- `--lang` is the language, which is `rust` without it.
- `--package` is the root package in Java & Kotlin, the root namespace in C# & C++, the prefix of
  the names in C, & the import path of the target folder in Go, which needs it.
- Only the Rust runtime is published yet, as the `proto-packet` crate, whose version must be the
  compiler's.

## Folders

- `compile/`: the compiler, with the `packet` command in `proto-packet-cli`.
- `dep/`: the runtimes, with the `proto-packet` crate in `dep-rust/`.
- `test/`: the end-to-end tests & the benchmarks.
- `plugins/`: the editor plugins, which start the language server of the `packet` command.

## License

ProtoPacket is under the MIT license. (see `LICENSE`)
