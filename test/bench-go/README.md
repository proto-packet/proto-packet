# bench-go

This module measures the speed of the generated ProtoPacket Go code, with the benchmarks of the
`testing` package.

It has the datasets of `test/bench-rust` in both of its flavours, from the same schema and the same
seed, so its values and its bytes are the ones of the Rust benchmarks.

## Running

```sh
go test -bench . -timeout 1h                      # every case, about 7 minutes
go test -bench '^BenchmarkDecode$'                # one measurement of every case
go test -bench '^BenchmarkDecode$/^small$'        # one measurement of one dataset
go test -bench '/^log-100$/message'               # every measurement of one case
go test -v                                        # a check of every case and its size
```

Every case is checked to read back the values of its data before anything is timed, so a
measurement that is broken can't post a fast number.

`test/test-go/build.sh` builds it and checks every case, so a change that breaks a check fails the
build. It doesn't time anything, since that takes too long.

## Cases

A case is a dataset in a flavour. (ex: `log-100/message`)

| Dataset | What it is                                                                                        |
|---------|---------------------------------------------------------------------------------------------------|
| `small` | One record of 8 mixed fields. This is the cost of one value.                                      |
| `log`   | 1, 100 and 10,000 HTTP log entries of 4 short strings and 3 integers.                             |
| `mesh`  | 100, 10,000 and 100,000 triangles of 12 floats. These are fixed-size records of numbers.          |
| `order` | One order with a customer, 1, 20 and 1,000 line items, a map of 8 strings, an enum and a variant. |
| `wide`  | One record of 32 optional `u32` fields with 2, 8 and 32 of them present.                          |
| `high`  | The fields of `wide` with the tag numbers 101 to 132. A message only.                             |

The `message` flavour declares every record as a `message`, which can change over time, and the
`struct` flavour as a `struct`, which can't. The data is made in the `model` package.

## Measurements

Every time is for one whole value of the dataset. (ex: the whole log)

| Measurement      | What is timed                                                                |
|------------------|------------------------------------------------------------------------------|
| `Encode`         | The native value to new bytes.                                               |
| `EncodeTo`       | The native value to bytes that are reused.                                   |
| `Decode`         | Bytes that aren't trusted to a native value.                                 |
| `Validate`       | Checking bytes that aren't trusted, without reading the values.              |
| `ReadAll`        | Validating the bytes, and then reading every field of a ref into a checksum. |
| `ReadAllTrusted` | Reading every field of a ref into a checksum, with no validation.            |
| `ReadOne`        | Reading one field of a late element of a ref, with no validation.            |
| `BuildNative`    | The data of the program to a native value, and then to bytes.                |
| `Build`          | The data of the program to bytes, with the generated builder.                |
| `ToJSON`         | The native value to JSON.                                                    |
| `FromJSON`       | JSON to a native value.                                                      |

A ref reads in place. A string adds its length, its first byte and its last byte to the checksum,
but a getter copies the whole string, since Go can't borrow one from bytes the caller can change.

## Generated Code

`schema/` is the code of `test/bench-rust/schema/proto-packet`, which is checked in.
`test/test-go/build.sh` writes it again.
