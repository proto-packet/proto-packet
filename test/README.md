# Test

This folder holds the ProtoPacket end-to-end tests.

- `schema/`: the test schema project, with a folder per feature.
- `test-rust/`: the Rust project, with its `src/` folder generated from the schema & its tests
  in `tests/`.
- `vectors/`: the test vectors that every language checks against, which the Rust tests record:
  a line of JSON for each value they check, with the schema name of its type, its JSON & the hex
  of its bytes.

Run `build.sh` to compile the schema, then format, lint, document & test the Rust project, which
records the test vectors.
