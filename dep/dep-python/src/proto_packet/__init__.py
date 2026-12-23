"""The runtime of the Python code that ProtoPacket generates.

- A struct, a message and a variant is a `Packet`, which encodes, decodes and has JSON text.
- Its encoded bytes are read in place by its `Ref`, and are set by its `Mut` and its `Buf`.
- A wrapper of an implementation of a service is a `Service`, which `asgi_app` serves.
- An `Authorize` function of `asgi_app` gets the context of each call.
- A client makes its calls through a `Transport`, such as a `LocalTransport` or an `HttpTransport`.
- The `support` module is for the generated code.
"""

from proto_packet._asgi import DEFAULT_BODY_LIMIT, Authorize, asgi_app
from proto_packet._client import ClientError, ClientErrorKind, LocalTransport, Transport
from proto_packet._codec import MAX_NESTED_LEVELS
from proto_packet._errors import DecodeError, EncodeError, JsonError, Reason
from proto_packet._forms import (
    MessageBuf,
    MessageRef,
    Ref,
    StructBuf,
    StructMut,
    StructRef,
    VariantBuf,
    VariantRef,
)
from proto_packet._http_transport import HttpTransport
from proto_packet._packet import (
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
from proto_packet._service import Format, Service, ServiceError, ServiceErrorReason
from proto_packet._values import (
    Date,
    Duration,
    Float128,
    FrozenMap,
    Microtime,
    Millitime,
    Nanotime,
    Probability8,
    Probability16,
    Probability32,
    Some,
    TimeOfDay,
)
from proto_packet._views import (
    BitsRef,
    ListRef,
    ListView,
    MappedList,
    MappedMap,
    MappedSet,
    MapRef,
    MapView,
    SetRef,
    SetView,
)

__all__ = [
    "DEFAULT_BODY_LIMIT",
    "MAX_NESTED_LEVELS",
    "Authorize",
    "BitsRef",
    "ClientError",
    "ClientErrorKind",
    "Date",
    "DecodeError",
    "Duration",
    "EncodeError",
    "Float128",
    "Format",
    "FrozenMap",
    "HttpTransport",
    "JsonError",
    "ListRef",
    "ListView",
    "LocalTransport",
    "MapRef",
    "MapView",
    "MappedList",
    "MappedMap",
    "MappedSet",
    "Message",
    "MessageBuf",
    "MessageRef",
    "Microtime",
    "Millitime",
    "Nanotime",
    "Packet",
    "Probability8",
    "Probability16",
    "Probability32",
    "Reason",
    "Ref",
    "Service",
    "ServiceError",
    "ServiceErrorReason",
    "SetRef",
    "SetView",
    "Some",
    "Struct",
    "StructBuf",
    "StructMut",
    "StructRef",
    "TimeOfDay",
    "Transport",
    "UnknownField",
    "Variant",
    "VariantBuf",
    "VariantRef",
    "asgi_app",
    "decode",
    "encode",
    "from_json",
    "to_json",
]
