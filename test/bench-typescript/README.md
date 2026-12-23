# proto-packet-bench

This program times the TypeScript runtime with the generated code of the `test/test-typescript` project.

## Running

```sh
npm ci
node src/main.ts                      # the whole suite, about a minute
node src/main.ts --quick              # a few seconds, only to check that it runs
node src/main.ts --only log           # only the datasets whose names start with `log`
```

The report is Markdown on standard output. Every dataset is checked to read back the same values before anything
is timed, so an operation that is broken can't post a fast time.

An argument that isn't one of these is an error, and so is a dataset that `--only` doesn't know.

The TypeScript `build.sh` formats and lints the benchmarks, but doesn't run them.

## Datasets

The datasets are types of the test schema. (`src/datasets.ts`)

| Dataset    | What it is                                                                          |
| ---------- | ----------------------------------------------------------------------------------- |
| `small`    | One user of a `bool`, a `uuid`, a `char` and a `string`, as a struct and a message. |
| `integers` | One value of each integer type, where 64 and 128 bits are bigints.                  |
| `log`      | 10,000 messages of a short string and a `u32`, in a list.                           |
| `mesh`     | 10,000 triangles of 12 `f32` values, in a list of structs.                          |
| `variants` | 10,000 variants of each case: a `u32`, a struct, a string and a `bool`.             |
| `map`      | A map of about 10,000 short strings to `u32` values.                                |

The data is made from a fixed seed, so every run times the same bytes. (`src/model.ts`)
A string is 4 to 23 letters, and one string in 8 has an `é`, which isn't ASCII.

## Columns

Every time is for one whole value of the dataset. (ex: the whole log)

| Column      | What is timed                                                                     |
| ----------- | --------------------------------------------------------------------------------- |
| `encode`    | The native value to bytes.                                                        |
| `build`     | A builder to bytes, whose lists and maps are mapped from the data of the program. |
| `decode`    | Bytes that aren't trusted to the native value.                                    |
| `validate`  | Making a ref, which checks the bytes without reading the values.                  |
| `read all`  | Making a ref, and then reading every field in place into a checksum.              |
| `read one`  | Reading one field of the last element of a ref that is already made.              |
| `to JSON`   | The native value to JSON text.                                                    |
| `from JSON` | JSON text to the native value.                                                    |

A string adds its length, its first code unit and its last one to the checksum, so getting to it is timed but
reading all of it isn't.

## Harness

The harness is `src/harness.ts`, with [tinybench](https://github.com/tinylibs/tinybench). Each operation warms up
for 200 ms, and is then sampled for a second. The time is the median of the samples.

A sample is a batch of calls that takes at least 20 µs, and its time is divided by the calls, since the timer of
a Mac ticks every 42 ns. The result of each call is kept, so the call can't be optimized away.
