# Test

This folder holds the ProtoPacket end-to-end tests.

- `schema/`: the test schema project, with a folder per feature.
- `test-rust/`: the Rust project, with its `src/` folder generated from the schema & its tests
  in `tests/`.

Run `build.sh` to compile the schema, then format, lint, document & test the Rust project.
