# Test

This folder holds the ProtoPacket end-to-end tests.

- `schema/`: the test schema project, with a folder per feature.
- `format/`: cases of an input schema file & the output it formats to, which stays as it is.
- `errors/`: schema files that must fail, each with its error code on its first line, & projects
  whose first schema file has its error code on its first line.
- `warnings/`: projects whose first schema file has its warning code on its first line, or that
  have no warnings without one.
- `breaking/`: cases of an old & a new project, whose new project has the code of the change that
  breaks the old one on the first line of its first schema file, or breaks nothing without one. The
  `args` file of a case has more arguments of the command.
- `test-<language>/`: the project of each language, with its code generated from the schema & its
  tests, which check every test vector. (ex: `test-rust/`, `test-cpp/` & `test-typescript/`)
- `vectors/`: the test vectors that every language checks against, which the Rust tests record:
  a line of JSON for each value they check, with the schema name of its type, its JSON & the hex
  of its bytes. Its `invalid.jsonl` is written by hand, with a line for each encoding that every
  reader rejects, with the schema name of its type, the hex of its bytes & the Rust error.
- `test-lsp/`: the tests of the language server, which open & edit the schema project in its
  `project/` folder.
- `test-dependencies/`: the schemas & Rust crates of three projects that depend on each other, which
  every language tests too. (see its `README.md`)
- `bench-rust/`: the benchmarks, which compare the speed & the size of ProtoPacket with other
  binary formats. The build runs them once in their quick form, which checks what every format
  reads. (see its `README.md`)
- `fuzz-rust/`: the fuzz targets, which check the generated code of the Rust project with any
  bytes, & the formatter with any text. (see its `README.md`)
- `fuzz-c/`: the fuzz targets of the C runtime, which check the generated code of the C project
  with any bytes. `test-c/build.sh` runs each over its seeds. (see its `README.md`)
- `bench-typescript/`: the benchmarks of the TypeScript runtime, on the generated code of the
  TypeScript project, which are run by hand. (see its `README.md`)
- `fuzz-typescript/`: the fuzz targets, which check the generated code of the TypeScript project &
  its runtime with any bytes. (see its `README.md`)
- `bench-csharp/` & `fuzz-csharp/`: the benchmarks & the fuzz targets of the C# runtime, which
  `test-csharp/build.sh` builds & checks. (see their `README.md`)

Run `build.sh` to compile & format the schema, format each case of `format/`, check each schema file
& project of `errors/` fails with its error, check the warnings of each project of `warnings/` & the
changes of each case of `breaking/`, then format, lint, document & test the Rust project, which
records the test vectors, generate, format & lint the benchmarks, format & lint the fuzz targets &
run each over its seeds, & test the language server.

The project of each language has a `build.sh`, which generates its code, then formats, lints &
tests its runtime & its project, except `test-rust/`, which the `build.sh` here builds. The root
`build.sh` runs them all. The one of `test-typescript/` also formats & lints its benchmarks & its
fuzz targets, & runs each target over its seeds. Its `json/` folder has the types of the JSON of the
same projects, which its tests check against the JSON that the codecs write.
