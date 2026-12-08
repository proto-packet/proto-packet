"""The runtime of the Python code that ProtoPacket generates.

- A struct, a message & a variant is a `Packet`, which encodes, decodes & has JSON text.
- The `support` module is for the generated code.
"""

from proto_packet._errors import DecodeError, EncodeError, JsonError, Reason
from proto_packet._packet import (
    MAX_NESTED_LEVELS,
    Message,
    Packet,
    Struct,
    UnknownField,
    Variant,
    decode,
    encode,
    from_json,
    to_json,
)
from proto_packet._values import (
    Date,
    Duration,
    FrozenMap,
    Microtime,
    Millitime,
    Nanotime,
    Some,
    TimeOfDay,
)

__all__ = [
    "MAX_NESTED_LEVELS",
    "Date",
    "DecodeError",
    "Duration",
    "EncodeError",
    "FrozenMap",
    "JsonError",
    "Message",
    "Microtime",
    "Millitime",
    "Nanotime",
    "Packet",
    "Reason",
    "Some",
    "Struct",
    "TimeOfDay",
    "UnknownField",
    "Variant",
    "decode",
    "encode",
    "from_json",
    "to_json",
]
