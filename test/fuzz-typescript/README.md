# proto-packet-fuzz

This program fuzzes the TypeScript runtime with the generated code of the `test/test-typescript` project.

The targets check each struct, message and variant of the project, which `targets/support.ts` lists from
the generated code, and its services. The runtime is the one of TypeScript and JavaScript, so this fuzzes both.

## Targets

- `decode`: any bytes as an encoding of each struct, message and variant.
  - Bytes that aren't valid must fail with a `PacketError`, in every form.
  - Bytes that are valid must read the same in every form, and a buf must own a copy of them.
  - Bytes that are valid must be the one encoding of their value, so each form encodes back to them.
- `json`: any bytes as the JSON of each struct, message and variant.
  - Text that isn't valid must fail with a `PacketError`. Bytes that aren't UTF-8 are skipped.
  - A value that is read must read back the same from its own JSON, which it writes the same.
  - A value that is read must decode back the same from its encoding.
- `router`: any query and content type on each call of each service, through its fetch handler.
  - The input is a line with the query, a line with the content type, then the request.
  - The format must be the `fmt` parameter, then the content type, then binary.
  - A format that isn't supported must be an unsupported media type.
  - The response must be the one the service gives for the format.
  - An unauthorized call, an unknown path and another method must each get their error.
- `services`: any bytes as the request of each call of each service, in binary and in JSON.
  - A request that isn't valid must be a bad request.
  - A binary request and the JSON of the request must get the same response.
  - The bytes as a response must read the same through a client, or be an invalid response.
  - The bytes as the name of a call that the service doesn't have must not be found.
- `setters`: each function that changes a buf or a mut, with the fields of another encoding.
  - The input is two bytes of a type, a length, an index, a first encoding of the length, then a second encoding.
  - A change must leave the encoding of the value with the change, which must read back.
  - A change that is undone or that fails must leave the bytes as they were.
  - A variant that is set to another one must have its bytes.

A target is a module with a `fuzz` function of the bytes of an input, which throws or rejects when the input fails.
The bytes are a Node `Buffer`, as a program may give too.

## Seeds

`seeds.ts` has the seeds of each target, which `node seeds.ts <folder>` writes to a folder for each target.

- The seeds are the test vectors: their bytes for `decode`, and their JSON for `json`.
- The seeds of `setters` pair the bytes of each vector with the next one of its type.
- The seeds of `router` and `services` are the requests and the responses of the service vectors.
- The inputs in `inputs/<target>/` are seeds too, as the hex of their bytes, such as an input that failed.
- `node --test` runs each target over its seeds, which needs no fuzzer. The TypeScript `build.sh` runs it.

## Running

It runs with [Jazzer.js](https://github.com/CodeIntelligenceTesting/jazzer.js), which `fuzz.sh` installs when it is missing.

```sh
./fuzz.sh decode                # five minutes
./fuzz.sh json 600              # ten minutes
```

- The first argument is the target, then the seconds, then any more options of libFuzzer.
- The seeds are written to `corpus/`, and each input that reaches new code is kept there.
- An input that fails is saved in `artifacts/`.
- Jazzer.js instruments the runtime, but not the generated code, since it only instruments JavaScript.
- An error keeps only the frame it is thrown from, and the bug detectors other than prototype pollution are off,
  which makes it about 3 times faster.
