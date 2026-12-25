# proto-packet-fuzz for C

These targets fuzz the C runtime with the generated C code of the test schema.

The targets check each type of `test/test-c/gen/test`, with the checks of the C tests, under
AddressSanitizer and UndefinedBehaviorSanitizer.

## Targets

- `decode`: any bytes as an encoding of each type.
    - A ref and a buf must accept the bytes when decoding does, and fail with the same error
      otherwise.
    - Bytes that decode must be the one encoding of their value.
    - The ref, the bufs and the mut of bytes that decode must agree with their value.
    - A message must be the one without a field after the field is removed by its tag.
- `json`: the number of a type in two bytes, then any bytes as its JSON.
    - A value that is read must write JSON that reads back to a value with the same JSON.
    - A value that is read and can be encoded must decode back to a value with the same JSON.
- `setters`: the length of an encoding in two bytes, that encoding, then a second one of each type.
    - A field, a case, an element or a map entry of the second is set in a buf of the first.
    - An element or an entry of the first is removed from its set or its map.
    - The buf must then have the encoding of the value with the change.

## Seeds

`seeds.sh` writes the seeds of each target to a folder, which needs `jq` and `perl`.

- The seeds are the test vectors, and those of `setters` pair each with the next one of its type.
- The seeds also have each input that failed a target once, in the folder of the target in
  `regressions/`.
- `test/test-c/build.sh` runs each target over its seeds, which needs no fuzzer.
- A compiler without libFuzzer, like gcc or Apple's clang, builds the targets with a driver that
  runs each input file once.

## Running

It needs a clang with libFuzzer, like LLVM's clang from Homebrew on macOS.

```sh
./fuzz.sh decode                # a minute
./fuzz.sh json 600              # ten minutes
./fuzz.sh json 600 -fork=8      # ten minutes on 8 cores
CC="$(brew --prefix llvm@22)/bin/clang" ./fuzz.sh decode
```

- The first argument is the target, then the seconds, then any more options of libFuzzer.
- A target gets the tokens of its dictionary when it has one. (ex: `json.dict`)
- The seeds are written to `corpus/`, and each input that reaches new code is kept there.
- An input that fails is saved in `artifacts/`.
