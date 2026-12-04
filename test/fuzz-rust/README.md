# proto-packet-fuzz

This program fuzzes the decoders of the generated ProtoPacket Rust code.

- The `decode` target checks any bytes as an encoding of each struct, message & variant of the
  `test/test-rust` library, which `build.rs` lists from the generated code.
- Bytes that are valid must read the same in every form, & must be the one encoding of their value.

## Running

It needs a nightly toolchain & `cargo install cargo-fuzz`.

```sh
./fuzz.sh                # a minute
./fuzz.sh 600            # ten minutes
./fuzz.sh 600 -fork=8    # ten minutes on 8 cores
```

- The seeds are the test vectors, & each input that reaches new code is kept in `corpus/`.
- An input that fails is saved in `artifacts/`.
