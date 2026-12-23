# proto-packet-test-lsp

This library tests the ProtoPacket language server.

- The `src/` folder has a client of the language server, which runs `packet lsp` from
  `compile/target/debug`. `test/build.sh` builds it first.
- The `tests/` folder has a file of tests for each feature of the language server.
- The `project/` folder is the schema project the tests open and edit. A test never writes its
  files, and a test of files that change on disk writes a copy of it in the target folder.
