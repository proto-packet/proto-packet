# proto-packet-test

This library tests the generated ProtoPacket Rust code.

- The `src/` folder is generated from the `test/schema` project by `test/build.sh`.
- The `tests/` folder has a file of tests for each schema file.

## Miri

`miri.sh` runs the tests under [Miri](https://github.com/rust-lang/miri), which checks the unsafe
code of the runtime and the generated code for undefined behavior.

It needs a nightly toolchain with the `miri` and `rust-src` components.

```sh
./miri.sh                                         # every test file, little-endian
./miri.sh s390x-unknown-linux-gnu                 # every test file, big-endian
./miri.sh s390x-unknown-linux-gnu struct_maps     # one test file
SHARD=1/2 ./miri.sh                               # the first half of the test files
```

- The first argument is the target, then the test files.
- Miri interprets the tests, so any target runs on any machine.
- The default target is `x86_64-unknown-linux-gnu`.
- The CBOR tests fail on an ARM target, where a dependency has inline assembly.
- A test file that runs for half an hour is stopped, and fails.
- The large arrays of `boxing` are skipped, since they take hours.
