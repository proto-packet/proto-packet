# ProtoPacket.Fuzz

This program fuzzes the generated ProtoPacket C# code and the C# runtime.

The targets check the types of `test/test-csharp/ProtoPacket.Test.Schema`, which it lists from the
generated code.

## Targets

An input is a line with the schema name of a type, then the value. (ex: `structs.lists.ListFields`)

- `decode`: any bytes as an encoding of each struct, message and variant.
    - Bytes that are valid must read the same in every form.
    - Bytes that are valid must be the one encoding of their value.
    - Bytes that aren't valid must fail validation too.
- `json`: any bytes as the JSON of each struct, message and variant.
    - A value that is read must read back the same from its own JSON, and write the same JSON.
    - A value that is read must read back the same from its encoding.

A failure is an exception that isn't a `PacketException`, or a check that doesn't hold.

## Fuzzer

The fuzzer is in `Engine/`. SharpFuzz instruments the runtime and the generated code, so each branch
they take is counted, and the fuzzer keeps each input that takes new branches, as AFL does. It
changes an input as AFL's havoc stage does, with the JSON tokens as a dictionary for `json`.

- It needs no tool but the .NET SDK, so it runs the same on macOS and Linux.
- libFuzzer-dotnet and AFL need a native tool, and libFuzzer-dotnet is built for Linux and Windows
  only.
- An input names its type, since an exception costs about 20 microseconds and most inputs fail.

## Seeds

`seeds.sh` writes the seeds of each target to a folder, which needs `jq` and `xxd`.

- The seeds are the test vectors, and each input of `regressions/`, which found a bug.
- `test/test-csharp/build.sh` runs each target over its seeds, which needs no fuzzer.

## Running

```sh
./fuzz.sh decode                # five minutes
./fuzz.sh json 600              # ten minutes
dotnet run -- run json regressions/json         # each input of a folder, once
```

- The first argument is the target, then the seconds.
- The seeds are written to `corpus/`, and each input that reaches new code is kept there.
- An input that fails, or runs for more than 10 seconds, is saved in `artifacts/`.
