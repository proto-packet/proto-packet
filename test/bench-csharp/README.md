# ProtoPacket.Bench

This program measures the speed of the generated ProtoPacket C# code, with BenchmarkDotNet.

It has the datasets of `test/bench-rust` in both of its flavours, from the same schema and the same
seed, so its values and its bytes are the ones of the Rust benchmarks.

## Running

```sh
dotnet run -c Release -- --filter '*'                    # every case, which takes hours
dotnet run -c Release -- --filter '*' --job short        # every case, with fewer samples
dotnet run -c Release -- --filter '*Decode*'             # one measurement of every case
dotnet run -c Release -- --list flat                     # the name of each measurement
dotnet run -c Release -- --check                         # a check of every case and its size
```

Each argument but `--check` is an argument of BenchmarkDotNet. The report is in
`BenchmarkDotNet.Artifacts/`, with a table for each measurement and case.

Every case is checked to read back the values of its data before anything is timed, so a
measurement that is broken can't post a fast number.

`test/test-csharp/build.sh` builds it and runs `--check`, so a change that breaks a check fails the
build. It doesn't time anything, since that takes too long.

## Cases

A case is a dataset in a flavour. (ex: `log, 100 entries (message)`)

| Dataset | What it is                                                                                        |
|---------|---------------------------------------------------------------------------------------------------|
| `small` | One record of 8 mixed fields. This is the cost of one value.                                      |
| `log`   | 1, 100 and 10,000 HTTP log entries of 4 short strings and 3 integers.                             |
| `mesh`  | 100, 10,000 and 100,000 triangles of 12 floats. These are fixed-size records of numbers.          |
| `order` | One order with a customer, 1, 20 and 1,000 line items, a map of 8 strings, an enum and a variant. |
| `wide`  | One record of 32 optional `u32` fields with 2, 8 and 32 of them present.                          |
| `high`  | The fields of `wide` with the tag numbers 101 to 132. A message only.                             |

The `message` flavour declares every record as a `message`, which can change over time, and the
`struct` flavour as a `struct`, which can't. The data is made in `Model/`.

## Measurements

Every time is for one whole value of the dataset. (ex: the whole log)

| Measurement        | What is timed                                                                |
|--------------------|------------------------------------------------------------------------------|
| `encode`           | The native value to bytes, in a buffer that is reused.                       |
| `decode`           | Bytes that aren't trusted to a native value.                                 |
| `validate`         | Checking bytes that aren't trusted, without reading the values.              |
| `read all`         | Validating the bytes, and then reading every field of a ref into a checksum. |
| `read all trusted` | Reading every field of a ref into a checksum, with no validation.            |
| `read one`         | Reading one field of a late element of a ref, with no validation.            |
| `build native`     | The data of the program to a native value, and then to bytes.                |
| `build`            | The data of the program to bytes, with the generated builder.                |
| `to json`          | The native value to JSON text.                                               |
| `from json`        | UTF-8 JSON text to a native value.                                           |

A ref reads in place. A string adds its length, its first char and its last char to the checksum,
so getting to it is timed but reading all of it isn't.

## Generated Code

`Generated/` is the code of `test/bench-rust/schema/proto-packet`, which is checked in.
`test/test-csharp/build.sh` writes it again.
