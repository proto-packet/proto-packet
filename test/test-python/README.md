# proto-packet-test (Python)

This project tests the generated ProtoPacket Python code and the `proto_packet` runtime.

- The `proto_packet_test/` package is generated from the `test/schema` project by `build.sh`.
- The `proto_packet_names/` package is generated from the `schema/` folder of names and renames.
- The `errors/` folder has a schema file for each name conflict, with its error on its 1st line.
- The `tests/` folder has a file of tests for each area, and the tests of `test/vectors`.

```sh
./build.sh                                        # compiles, formats, lints and tests
PYTHON=python3.12 ./build.sh                      # with another Python
PACKET=/path/to/packet ./build.sh                 # with another compiler
```

- It needs Python 3.12 or later, and `uv` for ruff and mypy.
