# proto-packet-bench

This program compares the speed & the size of ProtoPacket with other binary formats.

## Running

```sh
cargo run --release                       # the whole suite, twice
cargo run --release -- --runs 3           # the whole suite, 3 times
cargo run --release -- --json out.json    # also write every value as JSON
cargo run --release -- --quick --runs 1   # a few seconds, only to check that it runs
cargo run --release -- --only log         # only one dataset
cargo run --release -- --setters          # setting one field of an encoded value
cargo run --release -- --sparse           # a message of 32 fields with few of them
cargo run --release -- --compress         # general compressors on the encoded bytes
cargo run --release -- --build            # from the data of a program to bytes
cargo run --release -- --experiments      # where the time of ProtoPacket goes
```

The report is Markdown on standard output. Every format is checked to read back the same values
before anything is timed, so a codec that is broken can't post a fast number.

An argument that isn't one of these is an error, & so is a dataset that `--only` doesn't know.

The test `build.sh` runs the suite & each other report once with `--quick`, so a change that
breaks a check fails the build.

## Formats

| Row                      | What it is                                                              |
|--------------------------|-------------------------------------------------------------------------|
| `proto-packet (message)` | Every record is a `message`, which can change over time.                |
| `proto-packet (struct)`  | Every record is a `struct`, which can never change.                     |
| `flatbuffers`            | Tables, with structs for the points of the mesh. The `flatbuffers` crate. |
| `capnp`                  | Cap'n Proto, with the `capnp` crate. The `packed` row is only its size.   |
| `protobuf (prost)`       | Protocol Buffers, with the `prost` crate.                               |
| `bincode`                | The `serde` derives of the data, with the `bincode` crate.              |
| `rkyv`                   | The `rkyv` derives of the data.                                         |

The two flavours of ProtoPacket are the same data with every record declared the other way. The
`message` flavour is the fair comparison to a Protocol Buffers message, a FlatBuffers table & a
Cap'n Proto struct, which can all change over time. The `struct` flavour is the fair comparison
to a FlatBuffers struct, rkyv & bincode, which can't.

## Datasets

| Dataset | What it is                                                                                  |
|---------|---------------------------------------------------------------------------------------------|
| `small` | One record of 8 mixed fields. This is the cost of one value.                                |
| `log`   | 1, 100 & 10,000 HTTP log entries of 4 short strings & 3 integers.                           |
| `mesh`  | 100, 10,000 & 100,000 triangles of 12 floats. These are fixed-size records of numbers.      |
| `order` | One order with a customer, 1, 20 & 1,000 line items, a map of 8 strings, an enum & a variant. |
| `wide`  | One record of 32 optional `u32` fields with 2, 8 & 32 of them present.                      |
| `high`  | The fields of `wide` with the tag numbers 101 to 132, in the formats that have tag numbers. |
| `pipeline` | Inputs of 3, 8 & 16 fields, each validated & read to build a summary. See [Pipeline](#pipeline). |

The data is made from a fixed seed, so every run measures the same bytes. (`src/model.rs`)

The floats of the mesh are normalized, so a reader checks each one, which the other formats
don't. A float that keeps its bits needs options.

In the `message` flavour the mesh is a message with a list of structs, which is how a mesh that
can get new fields is written.

## Columns

Every time is for one whole value of the dataset. (ex: the whole log)

| Column             | What is timed                                                                |
|--------------------|------------------------------------------------------------------------------|
| `encode`           | The format's own in-memory values to bytes, in a buffer that is reused.      |
| `decode`           | Bytes that aren't trusted to owned values.                                   |
| `decode trusted`   | Bytes that are trusted to owned values, with no validation.                  |
| `validate`         | Checking bytes that aren't trusted, without reading the values.              |
| `read all`         | Validating the bytes, & then reading every field in place into a checksum.   |
| `read all trusted` | Reading every field in place into a checksum, with no validation.            |
| `read one`         | Reading one field of a late element, with no validation.                     |

The JSON also has `encode + lz4` & `lz4 + decode`, which are `encode` & `decode` with the bytes
compressed & decompressed by LZ4 around them.

Each dataset also has a table of its sizes: the encoded bytes, & those bytes compressed with LZ4
& with zstd at level 3. A dataset of 100 KB or more has a table of its throughput too, which is
its encoded size over each time.

What a format reads in place is checked against the same checksum as the data itself. A string
adds its length, its first byte & its last byte to the checksum, so getting to it is timed but
reading all of it isn't.

Some cells mean something a little different for a format, & some are empty.

- ProtoPacket & Protocol Buffers encode from their own generated types, which are built before
  the timing. FlatBuffers & Cap'n Proto have no such types, so they build from the data of the
  benchmark with their builders. bincode & rkyv serialize the data of the benchmark itself.
- The `decode` of FlatBuffers is its object API. The `decode` of Cap'n Proto converts to the data
  of the benchmark by hand, since the crate has no owned types.
- Protocol Buffers & bincode can't read in place. Their `read all` & `read one` decode the whole
  value first, & they have no `validate` apart from `decode`.
- Cap'n Proto has no pass that validates a message, so its `validate` is empty. A reader checks
  each pointer as it follows it. Its `read all` reads each text as a `str`, which checks that it
  is UTF-8, & its `read all trusted` reads each text as bytes. A dataset without text has no
  `read all trusted`, since it would be its `read all`.
- The `encode` of Cap'n Proto builds the message in a scratch space that is reused, & then copies
  it to the output buffer.

## Pipeline

The `pipeline` rows time the main job of a service: validate an input, read most of its fields, &
then build & encode a result. Each row runs over 32,768 different inputs, with each field present at
100%, 75% or 50%. The inputs are one after another in one buffer. The fields are read in a scrambled
order, as a program reads them. A string is 4 to 23 letters, & one string in 8 has an `é`, which
isn't ASCII. Each time is for one input, & its bytes are the average input.

A newer CPU can learn the branches of a few thousand inputs that repeat: with 2,048 inputs, an AMD
EPYC 9555P validated the 8-field input almost 3 times faster than with 8,192.

| Column                   | What is timed                                                     |
|--------------------------|-------------------------------------------------------------------|
| `pipeline`               | Validating an input, reading it, & building & encoding the summary. |
| `validate`               | Validating an input alone. ProtoPacket only.                      |
| `read, no check`         | Reading the fields of an input, with no validation. ProtoPacket only. |
| `read & build, no check` | Reading & then building & encoding the summary, with no validation. ProtoPacket only. |

- ProtoPacket reads in place & builds the summary with its generated builder, which borrows the
  input's strings.
- FlatBuffers reads in place, & builds with a builder that is reused.
- Cap'n Proto reads in place, & builds in a scratch space that is reused. An optional number is a
  union with a void case, & a text is read as a `str`, which checks that it is UTF-8.
- Protocol Buffers decodes the input, & moves its strings into the summary.
- Each format's summary is read back & checked against the summary of the input's own data.

## Harness

The harness is `src/harness.rs` & uses only the standard library. It sets the number of calls of
a sample so a sample takes about 40 ms, warms up for 150 ms, & takes the median of 11 samples.
The suite runs more than once, & the report has the lowest time of the runs. A `~` marks a time
whose runs are more than 10% apart, & times closer than that are ties.

The input of every measurement goes through `std::hint::black_box`, & so does its result.

## Schemas & Generated Code

The schemas are in `schema/`. The code they generate is checked in, so the benchmark builds
without the schema compilers. The test `build.sh` writes the ProtoPacket code again, & `generate.sh`
writes the code of the other formats, which needs `flatc`, `capnp` & `capnpc-rust`. The Protocol
Buffers types are written by hand with the derives of `prost`.

| Folder               | Generated by                                     |
|----------------------|--------------------------------------------------|
| `src/pp_message`     | `packet compile schema/proto-packet`             |
| `src/pp_struct`      | `packet compile schema/proto-packet`             |
| `src/fb_gen`         | `flatc --rust --gen-object-api schema/bench.fbs` |
| `src/capnp_gen`      | `capnp compile -o rust schema/bench.capnp`       |
