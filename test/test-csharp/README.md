# ProtoPacket.Test

These projects test the generated ProtoPacket C# code.

- `ProtoPacket.Test.Schema/` is a library of the generated code, from `test/schema` & `renames/`.
- `ProtoPacket.Test/` has the tests: the vectors of `test/vectors` & a file of tests for each area.
- `renames/` is a schema of the `csharp.name` configs.
- `errors/` has the schemas the C# generator rejects, each with its error code on its first line.

## Build

`build.sh` generates the code, checks the errors & the format, & runs the tests. It also builds
`test/bench-csharp` & checks its cases, & runs each target of `test/fuzz-csharp` over its seeds.

```sh
./build.sh                                        # the compiler of this repo
PACKET=/path/to/packet ./build.sh                 # another compiler
```

- The compiler must be built first, with `cargo build -p proto-packet-cli` in `compile/`.
- It needs the .NET 10 SDK, `jq` & `xxd`, & fetches xUnit, BenchmarkDotNet & SharpFuzz from NuGet.
- It builds `dep/dep-csharp-aspnetcore` too, & serves the test services with Kestrel on a free port.
- The analyzers check the generated code, beside the rules on names from the schema.
