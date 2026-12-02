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

## Folders

- `compile/`: the compiler, with the `packet` command in `proto-packet-cli`.
- `dep/dep-rust/`: the `proto-packet` crate.
- `test/`: the end-to-end tests & the benchmarks.
- `plugins/`: the editor plugins, which start the language server of the `packet` command.

## License

ProtoPacket is under the MIT license. (see `LICENSE`)
