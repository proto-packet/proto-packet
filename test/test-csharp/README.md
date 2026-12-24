# ProtoPacket.Test

These projects test the generated ProtoPacket C# code.

- `ProtoPacket.Test.Schema/` is a library of the generated code, from `test/schema` and `renames/`.
- `ProtoPacket.Test/` has the tests: the vectors of `test/vectors` and a file of tests for each
  area.
- `renames/` is a schema of the `csharp.name` configs, and of names that conflict in C#.
- `errors/` has the schemas the C# generator rejects, each with its error code on its first line.

## Build

`build.sh` generates the code, checks the errors and the format, and runs the tests. It also builds
`test/bench-csharp` and checks its cases, and runs each target of `test/fuzz-csharp` over its seeds.

```sh
./build.sh                                        # the compiler of this repo
PACKET=/path/to/packet ./build.sh                 # another compiler
```

- The compiler must be built first, with `cargo build -p proto-packet-cli` in `compile/`.
- It needs the .NET 10 SDK, `jq` and `xxd`, and fetches xUnit, BenchmarkDotNet and SharpFuzz from
  NuGet.
- It builds `dep/dep-csharp-aspnetcore` too, and serves the test services with Kestrel on a free
  port.
- The analyzers check the generated code, beside the rules on names from the schema.
