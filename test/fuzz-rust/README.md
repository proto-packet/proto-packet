# proto-packet-fuzz

This program fuzzes the generated ProtoPacket Rust code and the schema formatter.

The targets check the types of the `test/test-rust` library, which `build.rs` lists from the
generated code. The `fmt` target checks the formatter of the compiler.

## Targets

- `codec`: any bytes in the codec of the compiler, as each struct, message and variant.
    - The bytes and the JSON that the generated type rejects must be rejected.
    - The JSON and the bytes that the generated type writes must be written.
- `decode`: any bytes as an encoding of each struct, message and variant.
    - Bytes that are valid must read the same in every form.
    - Bytes that are valid must be the one encoding of their value.
- `fmt`: any text as a schema file that is formatted.
    - A formatted file must format to itself.
    - A formatted file must be the same schema as the file, with the same comments.
    - A file that isn't valid must have the same errors once it is formatted.
- `json`: any bytes as the JSON of each struct, message and variant.
    - A value that is read must read back the same from its own JSON and from its encoding.
    - Floats are read with the `float_roundtrip` feature of `serde_json`.
- `router`: any query and content type on each call of each service, through its axum router.
    - The input is a line with the query, a line with the content type, then the request.
    - The format must be the `fmt` parameter, then the content type, then binary.
    - A format that isn't supported must be an unsupported media type.
    - The response must be the one the service gives for the format.
- `services`: any bytes as the request of each call of each service, in binary and in JSON.
    - A request that isn't valid must be a bad request.
    - A binary request and the JSON of the request must get the same response.
- `setters`: each function that changes an encoded value, with the fields of another encoding.
    - A field, an element, a map entry or a set element that is set must read back.
    - A change that is undone or that fails must leave the bytes as they were.
    - A variant that is set to the case of another one must have its bytes.
    - A message with fields removed must have the bytes of its native message without them.
    - The `Mut` of a struct is checked like its buf.
    - The `ViewMut` of a struct must leave the same value in a buf and in a native struct.

## Seeds

`seeds.sh` writes the seeds of each target to a folder, which needs `jq` and `xxd`.

- The seeds are the test vectors, or the schema files of the tests for `fmt`.
- `test/build.sh` runs each target over its seeds, which needs no fuzzer.

## Running

It needs a nightly toolchain and `cargo install cargo-fuzz`.

```sh
./fuzz.sh decode                # a minute
./fuzz.sh json 600              # ten minutes
./fuzz.sh json 600 -fork=8      # ten minutes on 8 cores
```

- The first argument is the target, then the seconds, then any more options of libFuzzer.
- The seeds are written to `corpus/`, and each input that reaches new code is kept there.
- An input that fails is saved in `artifacts/`.
