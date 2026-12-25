# proto-packet-test-codec

This library tests the ProtoPacket codec, which reads and writes values without generated code.

- The `src/` folder reads the schema project in `test/schema` and the test vectors in
  `test/vectors`.
- The `tests/` folder checks that the codec decodes and encodes every vector, that it reads every
  other form of the JSON, and that its errors have the place of the invalid value.

`packet decode` and `packet encode` are the codec, and `test/build.sh` runs them too.
