# proto-packet-codec

This library aids in reading and writing encoded ProtoPacket values without generated code.

A codec has the schema of a project, and it can read and write a value of any type of it.

- It decodes the bytes of a value to its JSON, and encodes the JSON of a value to its bytes.
- The bytes and the JSON are those of the generated code, in every language.
- It checks the bytes as the generated code does, so it only decodes a valid encoding.
- An error has the place of the value it is about. (ex: `cards[3].rank`)
