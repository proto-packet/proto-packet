# proto-packet-fuzz

This program fuzzes the generated ProtoPacket Rust code.

The targets check the types of the `test/test-rust` library, which `build.rs` lists from the
generated code.

## Targets

- `decode`: any bytes as an encoding of each struct, message & variant.
    - Bytes that are valid must read the same in every form.
    - Bytes that are valid must be the one encoding of their value.
- `json`: any bytes as the JSON of each of those types.
    - A value that is read must read back the same from its own JSON & from its encoding.
    - Floats are read with the `float_roundtrip` feature of `serde_json`.
- `services`: any bytes as the request of each call of each service, in binary & in JSON.
    - A request that isn't valid must be a bad request.
    - A binary request & the JSON of the request must get the same response.
- `setters`: each field of an encoded struct or message, set to the field of another encoding.
    - A field that is set must read back from a valid encoding.
    - A field that is set back must leave the bytes as they were.
    - The setters of an element, of a map entry & of a variant aren't checked.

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
