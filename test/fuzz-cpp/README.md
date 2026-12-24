# proto-packet-fuzz for C++

These targets fuzz the C++ runtime with the generated C++ code of the test schema.

The targets check each type of `test/test-cpp/generated/schema`, with the checks of the C++ tests,
under AddressSanitizer and UndefinedBehaviorSanitizer. The CMake project of the tests builds them.

## Targets

- `decode`: any bytes as an encoding of each type.
    - A ref, a buf and a mut must accept the bytes when decoding does.
    - Bytes that decode must be the one encoding of their value.
    - The ref, the buf, the mut and the builder of bytes that decode must agree with their value.
- `json`: any bytes as the JSON of each type.
    - A value that is read must read back the same from its own JSON, and write the same JSON.
    - A value that is read and can be encoded must read back the same from its encoding.
- `setters`: the length of an encoding in two bytes, that encoding, then a second one of each type.
    - A field, a case, an element, a map entry or a set element of the second is set in the first.
    - A buf and a mut must then have the encoding of the value with the change.
    - A field that is set to a view of itself must not change.
    - The two values must be in the order of their bytes.

## Seeds

`seeds.sh` writes the seeds of each target to a folder, which needs `jq` and `perl`.

- The seeds are the test vectors, and those of `setters` pair each with the next one of its type.
- The seeds also have each input that failed a target once, in the folder of the target in
  `regressions/`.
- `test/test-cpp/build.sh` runs each target over its seeds, which needs no fuzzer.
- That build has a driver in place of libFuzzer, which runs each input file once.

## Running

It needs a clang with libFuzzer, like LLVM's clang from Homebrew on macOS.

```sh
./fuzz.sh decode                # a minute
./fuzz.sh json 600              # ten minutes
./fuzz.sh setters 600 -fork=8   # ten minutes on 8 cores
CXX="$(brew --prefix llvm@22)/bin/clang++" ./fuzz.sh decode
```

- The first argument is the target, then the seconds, then any more options of libFuzzer.
- The seeds are written to `corpus/`, and each input that reaches new code is kept there.
- An input that fails is saved in `artifacts/`.
