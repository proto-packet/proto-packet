# proto-packet-fuzz

This program fuzzes the decoders of the generated ProtoPacket Rust code.

- The `decode` target checks any bytes as an encoding of each struct, message & variant of the
  `test/test-rust` library, which `build.rs` lists from the generated code.
- Bytes that are valid must read the same in every form, & must be the one encoding of their value.
- The `json` target checks any bytes as the JSON of each of those types.
- A value that is read from JSON must read back the same from its own JSON & from its encoding.
- The `json` target reads floats with the `float_roundtrip` feature of `serde_json`, since its
  default reader can be a bit off.

## Running

It needs a nightly toolchain, `cargo install cargo-fuzz` & `jq`.

```sh
./fuzz.sh decode                # a minute
./fuzz.sh json 600              # ten minutes
./fuzz.sh json 600 -fork=8      # ten minutes on 8 cores
```

- The first argument is the target, then the seconds, then any more options of libFuzzer.
- The seeds are the test vectors, & each input that reaches new code is kept in `corpus/`.
- An input that fails is saved in `artifacts/`.
