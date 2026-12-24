# proto-packet-bench

This program measures the speed of the generated ProtoPacket Java code, with JMH.

It has the datasets of `test/bench-rust` in both of its flavours, from the same schema and the same
seed, so its values and its bytes are the ones of the Rust benchmarks.

## Running

It runs with the Gradle wrapper of `test/test-java`, and needs Java 21 or later.

```sh
../test-java/gradlew run                                          # every case, about an hour
../test-java/gradlew run --args='decode'                          # one measurement of every case
../test-java/gradlew run --args='decode -p name=SMALL_MESSAGE'    # one measurement of one case
../test-java/gradlew run --args='-l'                              # the name of each measurement
../test-java/gradlew run --args='--check'                         # a check of every case and its size
```

Each argument but `--check` is an argument of JMH. (ex: `-prof gc` for the bytes it allocates)

Every case is checked to read back the values of its data before anything is timed, so a
measurement that is broken can't post a fast number.

`test/test-java/build.sh` builds it and runs `--check`, so a change that breaks a check fails the
build. It doesn't time anything, since that takes too long.

## Cases

A case is a dataset in a flavour. (ex: `LOG_100_MESSAGE`)

| Dataset | What it is                                                                                        |
|---------|---------------------------------------------------------------------------------------------------|
| `SMALL` | One record of 8 mixed fields. This is the cost of one value.                                      |
| `LOG`   | 1, 100 and 10,000 HTTP log entries of 4 short strings and 3 integers.                             |
| `MESH`  | 100, 10,000 and 100,000 triangles of 12 floats. These are fixed-size records of numbers.          |
| `ORDER` | One order with a customer, 1, 20 and 1,000 line items, a map of 8 strings, an enum and a variant. |
| `WIDE`  | One record of 32 optional `u32` fields with 2, 8 and 32 of them present.                          |
| `HIGH`  | The fields of `WIDE` with the tag numbers 101 to 132. A message only.                             |

The `MESSAGE` flavour declares every record as a `message`, which can change over time, and the
`STRUCT` flavour as a `struct`, which can't. The data is made in the `model` package.

## Measurements

Every time is for one whole value of the dataset. (ex: the whole log)

| Measurement      | What is timed                                                                |
|------------------|------------------------------------------------------------------------------|
| `encode`         | The native value to a new array of bytes.                                    |
| `encodeTo`       | The native value to bytes, in a writer that is reused.                       |
| `decode`         | Bytes that aren't trusted to a native value.                                 |
| `validate`       | Checking bytes that aren't trusted, without reading the values.              |
| `readAll`        | Validating the bytes, and then reading every field of a ref into a checksum. |
| `readAllTrusted` | Reading every field of a ref into a checksum, with no validation.            |
| `readOne`        | Reading one field of a late element of a ref, with no validation.            |
| `buildNative`    | The data of the program to a native value, and then to bytes.                |
| `build`          | The data of the program to bytes, with the generated builder.                |
| `toJson`         | The native value to JSON text.                                               |
| `fromJson`       | JSON text to a native value.                                                 |

A ref reads in place. A string adds its length, its first char and its last char to the checksum,
so getting to it is timed but reading all of it isn't.

## Generated Code

`src/generated/java/` is the code of `test/bench-rust/schema/proto-packet`, which is checked in.
`test/test-java/build.sh` writes it again.
