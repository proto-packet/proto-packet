# proto-packet-breaking

This library aids in finding the breaking changes between versions of ProtoPacket projects.

A change is breaking when the data that one version writes isn't read the same way by the other.

- A type is removed, or is a different kind of type.
- A struct has different fields, which changes its layout.
- A message field has a different type, or is removed without reserving its tag number.
- An enum or a variant case is removed, an enum case has a different tag number, or a variant
  case has a different type, or gains or loses its value.
- A call of a service is removed, or has a different request or response type.
- A reserved tag number or name isn't reserved anymore.
- A field or a case is renamed. Its name isn't in the binary data, but it is in the JSON and YAML
  data and in the generated code, so renames can be ignored.
- A sub-service is removed, or is a different service. It is only in the generated code, so it is
  ignored with the renames.

A type, a message field, a case, a call or a sub-service that is added isn't breaking, and neither
is a message field that is removed with its tag number reserved.
