# Test

This folder holds the ProtoPacket end-to-end tests.

- `schema/`: the test schema project, with a folder per feature.
- `wide/`: a schema of wide types and long names. The `build.sh` of a language whose code is
  generated formatted checks that its formatter leaves the code of these types as it is.
- `format/`: cases of an input schema file and the output it formats to, which stays as it is.
- `errors/`: schema files that must fail, each with its error code on its first line, and projects
  whose first schema file has its error code on its first line.
- `warnings/`: projects whose first schema file has its warning code on its first line, or that
  have no warnings without one.
- `breaking/`: cases of an old and a new project, whose new project has the code of the change that
  breaks the old one on the first line of its first schema file, or breaks nothing without one. The
  `args` file of a case has more arguments of the command.
- `test-<language>/`: the project of each language, with its code generated from the schema and its
  tests, which check every test vector. (ex: `test-rust/`, `test-cpp/` and `test-typescript/`)
- `vectors/`: the test vectors that every language checks against, which the Rust tests record:
  a line of JSON for each value they check, with the schema name of its type, its JSON and the hex
  of its bytes. Its `invalid.jsonl` is written by hand, with a line for each encoding that every
  reader rejects, with the schema name of its type, the hex of its bytes and the Rust error. Its
  `json.jsonl` is written by hand too, with a line for each JSON text that every reader reads to
  the same bytes, or that every reader rejects if the line has no bytes. A line without a text has
  the bytes of a value that has no JSON.
- `test-android/`: a program that tests the Java runtime and the generated code of the Java project on
  Android. Its `build.sh` runs it on the device or the emulator of `adb`, which the CI has one of.
- `test-codec/`: the tests of the codec, which decodes and encodes the test vectors without
  generated code. (see its `README.md`)
- `test-lsp/`: the tests of the language server, which open and edit the schema project in its
  `project/` folder.
- `test-dependencies/`: the schemas and Rust crates of three projects that depend on each other,
  which every language tests too. (see its `README.md`)
- `bench-rust/`: the benchmarks, which compare the speed and the size of ProtoPacket with other
  binary formats. The build runs them once in their quick form, which checks what every format
  reads. (see its `README.md`)
- `fuzz-rust/`: the fuzz targets, which check the generated code of the Rust project with any
  bytes, and the formatter with any text. (see its `README.md`)
- `fuzz-c/`: the fuzz targets of the C runtime, which check the generated code of the C project
  with any bytes. `test-c/build.sh` runs each over its seeds. (see its `README.md`)
- `fuzz-cpp/`: the fuzz targets of the C++ runtime, which check the generated code of the C++
  project with any bytes. `test-cpp/build.sh` runs each over its seeds. (see its `README.md`)
- `bench-typescript/`: the benchmarks of the TypeScript runtime, on the generated code of the
  TypeScript project, which are run by hand. (see its `README.md`)
- `fuzz-typescript/`: the fuzz targets, which check the generated code of the TypeScript project and
  its runtime with any bytes. (see its `README.md`)
- `bench-go/`: the benchmarks of the Go runtime, which `test-go/build.sh` builds and checks. (see its
  `README.md`)
- `bench-java/`: the benchmarks of the Java runtime, which `test-java/build.sh` builds and checks.
  (see its `README.md`)
- `bench-csharp/` and `fuzz-csharp/`: the benchmarks and the fuzz targets of the C# runtime, which
  `test-csharp/build.sh` builds and checks. (see their `README.md`)

Run `build.sh` to compile and format the schema, format each case of `format/`, check each schema
file and project of `errors/` fails with its error, check the warnings of each project of
`warnings/` and the changes of each case of `breaking/`, then format, lint, document and test the
Rust project, which records the test vectors, generate, format and lint the benchmarks, format and
lint the fuzz targets and run each over its seeds, and test the codec and the language server.

The project of each language has a `build.sh`, which generates its code, then formats, lints and
tests its runtime and its project, except `test-rust/`, which the `build.sh` here builds. The root
`build.sh` runs them all. The one of `test-typescript/` also formats and lints its benchmarks and
its fuzz targets, and runs each target over its seeds. Its `json/` folder has the types of the JSON
of the same projects, which its tests check against the JSON that the codecs write.
