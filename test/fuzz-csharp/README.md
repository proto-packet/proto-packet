# ProtoPacket.Fuzz

This program fuzzes the generated ProtoPacket C# code and the C# runtime.

The targets check the types of `test/test-csharp/ProtoPacket.Test.Schema`, which it lists from the
generated code.

## Targets

An input is a line with the schema name of a type, then the value. (ex: `structs.lists.ListFields`)
An input of `router` or `services` has the path of a call in place of the type.
(ex: `services.Greeter/greet`)

- `builders`: any bytes as an encoding of each struct, message and variant, whose value is built.
    - The builder of a value must encode to the bytes.
    - A builder whose maps and sets are given in reverse must encode to the bytes too.
- `decode`: any bytes as an encoding of each struct, message and variant.
    - Bytes that are valid must read the same in every form.
    - Bytes that are valid must be the one encoding of their value.
    - Bytes that aren't valid must fail validation too.
- `json`: any bytes as the JSON of each struct, message and variant.
    - A value that is read must read back the same from its own JSON, and write the same JSON.
    - A value that is read must read back the same from its encoding.
- `router`: any query and content type on each call of each service, through its router.
    - The value is a line with the query, a line with the content type, then the request.
    - The format must be the `fmt` parameter, then the content type, then binary.
    - A format that isn't supported must be an unsupported media type.
    - The response must be the one the service gives for the format.
    - An unauthorized call, an unknown path and another method must each get their error.
- `services`: any bytes as the request of each call of each service, in binary and in JSON.
    - A request that isn't valid must be a bad request.
    - A binary request and the JSON of the request must get the same response.
    - The bytes as a response must read the same through a client, or be an invalid response.
    - The bytes as the name of a call that the service doesn't have must not be found.
- `setters`: each function that changes a buffer, a mutable ref or a mutable view of a native value.
    - The value is a length, an index, a first encoding of the length, then a second encoding.
    - A field, an element, a map entry or a set element of the second encoding is set in the first.
    - A change must leave the encoding of the value with the change, which must read back.
    - A change that is undone or that fails must leave the bytes as they were.
    - A variant that is set to the case of another one must have its bytes.
    - A field that is got by its tag number must have the value it has in the native message.
    - A message with fields removed must have the bytes of its native message without them.

A failure is an exception that the runtime doesn't document, or a check that doesn't hold.

## Fuzzer

The fuzzer is in `Engine/`. SharpFuzz instruments the runtime and the generated code, so each branch
they take is counted, and the fuzzer keeps each input that takes new branches, as AFL does. It
changes an input as AFL's havoc stage does, with the JSON tokens as a dictionary for `json`,
`router` and `services`.

- It needs no tool but the .NET SDK, so it runs the same on macOS and Linux.
- libFuzzer-dotnet and AFL need a native tool, and libFuzzer-dotnet is built for Linux and Windows
  only.
- An input names its type, since an exception costs about 20 microseconds and most inputs fail.

## Seeds

`seeds.sh` writes the seeds of each target to a folder, which needs `jq` and `xxd`.

- The seeds are the test vectors, and each input of `regressions/`, which found a bug.
- The seeds of `setters` pair each vector with the next one of its type.
- The seeds of `router` and `services` are the requests and the responses of the service vectors.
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
