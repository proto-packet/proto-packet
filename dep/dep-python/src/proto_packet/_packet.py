"""The types of generated code: structs, messages, enums and variants."""

from __future__ import annotations

import dataclasses
import enum
import functools
import itertools
import operator
import struct
from collections.abc import Buffer, Callable, Iterator, Sequence
from types import CodeType
from typing import Any, Final, NamedTuple, NoReturn, Self

from proto_packet._codec import (
    MAX_LEN,
    MAX_NESTED_LEVELS,
    Codec,
    check_encode_level,
    check_len,
    check_level,
    check_size,
    decode_error,
    encode_error,
)
from proto_packet._collections import read_json_option
from proto_packet._errors import DecodeError, EncodeError, JsonError, Reason
from proto_packet._json import (
    JsonObject,
    describe,
    enter_level,
    expect_object,
    fail,
    json_string,
    object_end,
    parse_json,
)
from proto_packet._text import base64_from_text, base64_text, tag_from_text
from proto_packet._values import Some

_U16: Final = struct.Struct("<H")
_MESSAGE_HEAD: Final = struct.Struct("<HQ")

_ENDS: Final = tuple(struct.Struct(f"<{count}I") for count in range(64))
"""The end list of a message with tags up to 64, by its count."""

_HEADERS: Final = tuple(struct.Struct(f"<HQ{count}I") for count in range(64))
"""The header of a message with tags up to 64, by the count of its end list."""

_ROOMS: Final = (b"", *(bytes(header.size) for header in _HEADERS))
"""The room for the header of a message with tags up to 64, by the count of its fields."""

_CODECS: Final[dict[type[object], Codec[Any]]] = {}


def register(codec: Codec[Any], *classes: type[object]) -> None:
    """Registers the `codec` of the values of the `classes`."""
    for cls in classes:
        _CODECS[cls] = codec


def codec_of(cls: type[object]) -> Codec[Any]:
    """Gets the codec of the values of the class of generated code."""
    try:
        return _CODECS[cls]
    except KeyError:
        raise TypeError(
            f"`{cls.__qualname__}` isn't a type of generated code"
        ) from None


def check_dependency(
    name: str,
    cls: type[object],
    size: int | None,
    *,
    is_enum: bool = False,
    is_variant: bool = False,
    levels: int | None = None,
    counted: bool = False,
) -> None:
    """Checks that a type of another project is stored the way this code expects."""
    codec: Codec[Any] = codec_of(cls)
    actual_enum: bool = isinstance(codec, EnumCodec)
    actual_variant: bool = isinstance(codec, VariantCodec)
    actual_levels: int | None = (
        0
        if actual_enum
        else (codec._levels if isinstance(codec, PacketCodec) else None)
    )
    actual_counted: bool = isinstance(codec, PacketCodec) and codec._counted
    if (
        codec.size != size
        or actual_enum != is_enum
        or actual_variant != is_variant
        or actual_levels != levels
        or actual_counted != counted
    ):
        raise RuntimeError(f"`{name}` is from another version of its schema")


def encode(cls: type[object], value: Any) -> bytes:
    """Encodes the `value` of the type of the class of generated code.

    - Raises `EncodeError` if the value is out of the range of its type.
    """
    return encode_value(codec_of(cls), value)


def decode(cls: type[object], data: Buffer) -> Any:
    """Decodes a value of the type of the class of generated code from its `data`.

    - Raises `DecodeError` if the `data` isn't the one encoding of a value.
    """
    return decode_value(codec_of(cls), data)


def to_json(cls: type[object], value: Any) -> str:
    """Gets the JSON text of the `value` of the type of the class of generated code."""
    return json_value(codec_of(cls), value)


def from_json(cls: type[object], text: str | bytes | bytearray) -> Any:
    """Reads a value of the type of the class of generated code from its JSON `text`.

    - Raises `JsonError` if the text isn't JSON of a value.
    """
    return read_json_value(codec_of(cls), text)


def encode_value[T](codec: Codec[T], value: T) -> bytes:
    """Encodes the `value` with the `codec`."""
    out: bytearray = bytearray()
    try:
        codec.encode(value, out, MAX_NESTED_LEVELS)
    except (struct.error, OverflowError) as error:
        raise EncodeError(Reason.OUT_OF_RANGE, str(error)) from None
    return bytes(out)


def decode_value[T](codec: Codec[T], data: Buffer) -> T:
    """Decodes a value from its `data` with the `codec`."""
    b: bytes = data if type(data) is bytes else bytes(data)
    return codec.decode(b, 0, len(b), MAX_NESTED_LEVELS)


def json_value[T](codec: Codec[T], value: T) -> str:
    """Gets the JSON text of the `value` with the `codec`."""
    out: list[str] = []
    try:
        codec.write_json(value, out)
    except (struct.error, OverflowError) as error:
        raise EncodeError(Reason.OUT_OF_RANGE, str(error)) from None
    return "".join(out)


def read_json_value[T](codec: Codec[T], text: str | bytes | bytearray) -> T:
    """Reads a value from its JSON `text` with the `codec`."""
    j: Any = parse_json(text)
    try:
        return codec.read_json(j, MAX_NESTED_LEVELS)
    except DecodeError as error:
        raise JsonError(f"invalid bytes: {error}") from None


class Packet:
    """A value of a struct, a message or a variant of generated code."""

    __slots__ = ()

    def encode(self) -> bytes:
        """Encodes the value.

        - Raises `EncodeError` if the value is out of the range of its type.
        """
        return encode_value(codec_of(type(self)), self)

    @classmethod
    def decode(cls, data: Buffer) -> Self:
        """Decodes a value from its `data`.

        - Raises `DecodeError` if the `data` isn't the one encoding of a value.
        - A case of a variant decodes only that case.
        """
        value: object = decode_value(codec_of(cls), data)
        if not isinstance(value, cls):
            raise DecodeError(Reason.INVALID_VARIANT, f"not a `{cls.__qualname__}`")
        return value

    def to_json(self) -> str:
        """Gets the JSON text of the value."""
        return json_value(codec_of(type(self)), self)

    @classmethod
    def from_json(cls, text: str | bytes | bytearray) -> Self:
        """Reads a value from its JSON `text`.

        - Raises `JsonError` if the text isn't JSON of a value.
        - A case of a variant reads only that case.
        """
        value: object = read_json_value(codec_of(cls), text)
        if not isinstance(value, cls):
            raise JsonError(f"not a `{cls.__qualname__}`")
        return value


class Struct(Packet):
    """A value of a struct of generated code."""

    __slots__ = ()


class UnknownField(NamedTuple):
    """A field of a message that its type doesn't know, which is kept as its encoded bytes."""

    tag: int
    """The tag number."""

    value: bytes
    """The encoded value."""


class Message(Packet):
    """A value of a message of generated code."""

    __slots__ = ()

    unknown_fields: tuple[UnknownField, ...]
    """The fields the message doesn't know, which are written back when it is encoded."""

    def get_field(self, tag: int) -> Any:
        """Gets the value of the field with the `tag`, or `None` when it is absent.

        - A known field has the value of its attribute.
        - An unknown field has its encoded bytes.
        """
        attr: str | None = self._attr(tag)
        if attr is not None:
            return getattr(self, attr)
        for other, value in self.unknown_fields:
            if other == tag:
                return value
        return None

    def without_field(self, tag: int) -> Self:
        """Gets the message without the field with the `tag`, known or not.

        - It is the message itself when the field is absent.
        """
        if self.get_field(tag) is None:
            return self
        attr: str | None = self._attr(tag)
        if attr is not None:
            return self._replace(attr, None)
        unknown: tuple[UnknownField, ...] = tuple(
            field for field in self.unknown_fields if field.tag != tag
        )
        return self._replace("unknown_fields", unknown)

    def without_unknown_fields(self) -> Self:
        """Gets the message without the fields it doesn't know.

        - It is the message itself when it knows them all.
        - A message in a field keeps its own unknown fields.
        """
        return self._replace("unknown_fields", ()) if self.unknown_fields else self

    def _attr(self, tag: int) -> str | None:
        """Gets the attribute name of the field with the `tag`, or `None` when it is unknown."""
        codec: Any = codec_of(type(self))
        index: int | None = codec._tags.get(tag)
        if index is None:
            return None
        field: Field = codec._fields[index]
        return field.attr

    def _replace(self, attr: str, value: Any) -> Self:
        """Gets a copy of the message with the `value` as its attribute `attr`."""
        message: Any = self
        copy: Self = dataclasses.replace(message, **{attr: value})
        return copy


class Variant(Packet):
    """A value of a variant of generated code: one of its cases."""

    __slots__ = ()


class Lazy[T](Codec[T]):
    """The codec of a type of another module, which is found when it is first used.

    - So modules can hold each other's types.
    - Once found, its fns are used in place of these.
    """

    _get_type: Callable[[], type[object]]

    def __init__(
        self,
        get_type: Callable[[], type[T]],
        size: int | None,
        *,
        is_variant: bool = False,
    ) -> None:
        super().__init__(size, is_never_zero=is_variant)
        self._get_type = get_type

    def _codec(self) -> Codec[T]:
        codec: Codec[T] = codec_of(self._get_type())
        for name in _FORWARDED:
            setattr(self, name, getattr(codec, name))
        return codec

    def decode(self, b: bytes, s: int, e: int, levels: int) -> T:
        return self._codec().decode(b, s, e, levels)

    def encode(self, v: T, out: bytearray, levels: int) -> None:
        self._codec().encode(v, out, levels)

    def key(self, v: T) -> Any:
        return self._codec().key(v)

    def write_json(self, v: T, out: list[str]) -> None:
        self._codec().write_json(v, out)

    def read_json(self, j: Any, levels: int) -> T:
        return self._codec().read_json(j, levels)

    def key_text(self, v: T) -> str:
        return self._codec().key_text(v)

    def read_key_text(self, text: str) -> T:
        return self._codec().read_key_text(text)

    def of(self, raw: Any) -> T:
        return self._codec().of(raw)

    def raw(self, v: T) -> Any:
        return self._codec().raw(v)

    def read(self, m: memoryview, s: int, e: int) -> Any:
        return self._codec().read(m, s, e)

    def decode_packed(self, b: bytes, s: int, e: int, levels: int) -> tuple[T, ...]:
        return self._codec().decode_packed(b, s, e, levels)

    def encode_packed(self, values: Any, out: bytearray, levels: int) -> None:
        self._codec().encode_packed(values, out, levels)

    def write_absent(self, out: bytearray) -> None:
        self._codec().write_absent(out)

    def check_absent(self, b: bytes, s: int, e: int) -> None:
        self._codec().check_absent(b, s, e)


class LazyEnum[E: enum.IntEnum](Lazy[E | int]):
    """The codec of an enum of another module, which is found when it is first used."""

    def __init__(self, get_type: Callable[[], type[E]]) -> None:
        super().__init__(get_type, 2)
        self.is_never_zero = True
        self.is_text_key = True
        self.natural = True


_FORWARDED: Final = (
    "decode",
    "encode",
    "key",
    "write_json",
    "read_json",
    "key_text",
    "read_key_text",
    "of",
    "raw",
    "read",
    "decode_packed",
    "encode_packed",
    "write_absent",
    "check_absent",
)


class Uncounted[T](Codec[T]):
    """A type that doesn't count its levels, where a type that counts them holds it.

    - Every value of the type has the `most` levels, so they are checked in place of counting them.
    - The `levels` are passed on as they are.
    """

    __slots__ = ("_codec", "_most")

    def __init__(self, codec: Codec[T], most: int) -> None:
        super().__init__(
            codec.size,
            is_bit=codec.is_bit,
            is_never_zero=codec.is_never_zero,
            is_optional=codec.is_optional,
            is_text_key=codec.is_text_key,
            natural=codec.natural,
        )
        self._codec: Codec[T] = codec
        self._most: int = most

    def decode(self, b: bytes, s: int, e: int, levels: int) -> T:
        if levels < self._most:
            decode_error(Reason.NESTED_TOO_DEEP)
        return self._codec.decode(b, s, e, levels)

    def encode(self, v: T, out: bytearray, levels: int) -> None:
        if levels < self._most:
            encode_error(Reason.NESTED_TOO_DEEP)
        self._codec.encode(v, out, levels)

    def key(self, v: T) -> Any:
        return self._codec.key(v)

    def write_json(self, v: T, out: list[str]) -> None:
        self._codec.write_json(v, out)

    def read_json(self, j: Any, levels: int) -> T:
        if levels < self._most:
            fail(f"a value nests more than {MAX_NESTED_LEVELS} levels")
        return self._codec.read_json(j, levels)

    def read(self, m: memoryview, s: int, e: int) -> Any:
        return self._codec.read(m, s, e)

    def decode_packed(self, b: bytes, s: int, e: int, levels: int) -> tuple[T, ...]:
        if s < e and levels < self._most:
            decode_error(Reason.NESTED_TOO_DEEP)
        return self._codec.decode_packed(b, s, e, levels)

    def encode_packed(self, values: Sequence[T], out: bytearray, levels: int) -> None:
        if values and levels < self._most:
            encode_error(Reason.NESTED_TOO_DEEP)
        self._codec.encode_packed(values, out, levels)


class EnumCodec[E: enum.IntEnum](Codec[E | int]):
    """An enum: the `u16` of its tag number, where a tag the enum doesn't know stays an `int`.

    - Its JSON is the name of its case in the schema, or its tag number if it is unknown.
    """

    __slots__ = ("_by_name", "_by_tag", "_names")

    def __init__(self, cls: type[E]) -> None:
        super().__init__(2, is_never_zero=True, is_text_key=True, natural=True)
        self._by_tag: dict[int, E] = {}
        self._names: dict[int, str] = {}
        self._by_name: dict[str, E] = {}
        register(self, cls)

    def define(self, *cases: tuple[E, str]) -> None:
        """Defines the cases, with their names in the schema."""
        for case, name in cases:
            self._by_tag[int(case)] = case
            self._names[int(case)] = name
            self._by_name[name] = case

    def decode(self, b: bytes, s: int, e: int, levels: int) -> E | int:
        check_size(s, e, 2)
        return self.of(_U16.unpack_from(b, s)[0])

    def encode(self, v: E | int, out: bytearray, levels: int) -> None:
        out += _U16.pack(self.raw(v))

    def read(self, m: memoryview, s: int, e: int) -> Any:
        tag: int = _U16.unpack_from(m, s)[0]
        return self._by_tag.get(tag, tag)

    def of(self, raw: Any) -> E | int:
        if raw == 0:
            decode_error(Reason.INVALID_ENUM)
        tag: int = raw
        return self._by_tag.get(tag, tag)

    def raw(self, v: E | int) -> Any:
        tag: int = int(v)
        if not 1 <= tag <= 0xFFFF:
            encode_error(Reason.INVALID_ENUM, f"{tag} isn't a tag number")
        return tag

    def decode_packed(
        self, b: bytes, s: int, e: int, levels: int
    ) -> tuple[E | int, ...]:
        tags: tuple[int, ...] = struct.unpack_from(f"<{(e - s) // 2}H", b, s)
        return tuple(map(self.of, tags))

    def write_json(self, v: E | int, out: list[str]) -> None:
        tag: int = self.raw(v)
        name: str | None = self._names.get(tag)
        out.append(str(tag) if name is None else f'"{name}"')

    def read_json(self, j: Any, levels: int) -> E | int:
        if type(j) is str:
            return self.read_key_text(j)
        if type(j) is int and 1 <= j <= 0xFFFF:
            tag: int = j
            return self._by_tag.get(tag, tag)
        fail(f"expected the name or the tag number of a case, got {describe(j)}")

    def key_text(self, v: E | int) -> str:
        tag: int = self.raw(v)
        return self._names.get(tag) or str(tag)

    def read_key_text(self, text: str) -> E | int:
        case: E | None = self._by_name.get(text)
        if case is not None:
            return case
        tag: int | None = tag_from_text(text)
        if tag is None:
            fail(f"an unknown case {json_string(text)}")
        return self._by_tag.get(tag, tag)


class Field:
    """A field of a struct or a message, for its JSON and its order."""

    __slots__ = (
        "at",
        "attr",
        "bit",
        "codec",
        "entry",
        "flag",
        "is_optional",
        "is_some",
        "name",
        "prefix",
        "tag",
    )

    name: str
    """The name in the schema."""

    attr: str
    """The name of the attribute of the class."""

    codec: Codec[Any]
    """The codec of a value, which is that of the base type of an optional field of a struct."""

    tag: int
    """The tag number of a field of a message, or 0 for a field of a struct."""

    is_optional: bool
    """If the field can be absent, which every field of a message can."""

    is_some: bool
    """If a present value is in a `Some`, since its type is optional too."""

    prefix: str
    """The start of the JSON entry of the field, after the entry before it."""

    at: int | None
    """The offset of a field of a struct in whole bytes."""

    bit: int | None
    """The bit of a field of a struct stored as a bit, from the start of the struct."""

    entry: int | None
    """The index of the entry of the tail of a field of a struct stored there."""

    flag: int | None
    """The presence bit of an optional field of a struct, from the start of the struct.

    - An optional field without one is absent as zeros, or as an empty entry of the tail.
    """

    def __init__(
        self,
        name: str,
        attr: str,
        codec: Codec[Any],
        *,
        tag: int = 0,
        optional: bool = False,
        some: bool = False,
        at: int | None = None,
        bit: int | None = None,
        entry: int | None = None,
        flag: int | None = None,
    ) -> None:
        self.name = name
        self.attr = attr
        self.codec = codec
        self.tag = tag
        self.is_optional = optional or tag != 0
        self.is_some = some
        self.prefix = f",{json_string(name)}:"
        self.at = at
        self.bit = bit
        self.entry = entry
        self.flag = flag

    def read_element(self, j: Any, levels: int) -> Any:
        """Reads the field from its element of the JSON array of a struct."""
        if self.is_optional:
            return read_json_option(self.codec, j, levels)
        return self.codec.read_json(j, levels)


def _write_fields(fields: tuple[Field, ...], v: object, out: list[str]) -> int:
    """Writes the JSON entries of the fields of `v` that are present. Returns where they start."""
    start: int = len(out)
    for field in fields:
        value: Any = getattr(v, field.attr)
        if field.is_optional:
            if value is None:
                continue
            if field.is_some:
                value = value.value
        out.append(field.prefix)
        field.codec.write_json(value, out)
    return start


def _key_of(fields: tuple[Field, ...], v: object) -> tuple[Any, ...]:
    """Gets the key of the struct `v`: the keys of its fields, where an absent field is first."""
    keys: list[Any] = []
    for field in fields:
        value: Any = getattr(v, field.attr)
        if field.is_optional:
            if value is None:
                keys.append((False,))
                continue
            keys.append(
                (True, field.codec.key(value.value if field.is_some else value))
            )
        else:
            keys.append(field.codec.key(value))
    return tuple(keys)


@functools.cache
def _maker_code(count: int) -> CodeType:
    """Compiles the function of `_maker` for a class with `count` attributes."""
    args: str = ", ".join(f"v{index}" for index in range(count))
    lines: list[str] = [f"def make({args}):", "    value = new(cls)"]
    lines.extend(f"    set{index}(value, v{index})" for index in range(count))
    lines.append("    return value")
    return compile("\n".join(lines), "<proto_packet>", "exec")


def _maker[T](cls: type[T], attrs: Sequence[str]) -> Callable[..., T]:
    """Gets a function that makes a value of a frozen class from the values of its `attrs`.

    - It sets the slots of the value, which takes half the time of the constructor.
    """
    names: dict[str, Any] = {"cls": cls, "new": object.__new__}
    for index, attr in enumerate(attrs):
        names[f"set{index}"] = getattr(cls, attr).__set__
    exec(_maker_code(len(attrs)), names)
    make: Callable[..., T] = names["make"]
    return make


class PacketCodec[T](Codec[T]):
    """A struct, a message or a variant, whose bytes its `Ref` class reads in place.

    - A type that is `counted` needs one of its levels, and gives one less to its values.
    - Only a type that can run out of levels counts them. (see `Uncounted`)
    """

    __slots__ = ("_cls", "_counted", "_levels", "_ref")

    def __init__(
        self,
        cls: type[T],
        ref: type[Any],
        size: int | None,
        *,
        is_variant: bool = False,
        levels: int | None = None,
        counted: bool = False,
    ) -> None:
        super().__init__(size, is_never_zero=is_variant)
        self._cls: type[T] = cls
        self._ref: type[Any] = ref
        self._levels: int | None = levels
        self._counted: bool = counted
        ref._codec = self
        register(self, cls)

    def read(self, m: memoryview, s: int, e: int) -> Any:
        return self._ref._at(m[s:e])


class StructCodec[T](PacketCodec[T]):
    """A struct: its fields in whole bytes, its bits, its end list and its variable-size fields.

    - Its JSON is an object of its fields, and a reader also takes an array of them.
    - A variable-size struct has its end list at `ends`.
    """

    __slots__ = ("_by_name", "_ends", "_entries", "_fields", "make")

    make: Callable[..., T]
    """Makes a value from the values of its fields."""

    def __init__(
        self,
        cls: type[T],
        ref: type[Any],
        size: int | None,
        ends: int = 0,
        *,
        levels: int | None = None,
        counted: bool = False,
    ) -> None:
        super().__init__(cls, ref, size, levels=levels, counted=counted)
        self._fields: tuple[Field, ...] = ()
        self._by_name: dict[str, int] = {}
        self._ends: int = ends
        self._entries: int = 0

    def define(self, *fields: Field) -> None:
        """Defines the fields, in the order they are declared."""
        self._fields = fields
        self._by_name = {field.name: index for index, field in enumerate(fields)}
        self._entries = sum(field.entry is not None for field in fields)
        self.make = _maker(self._cls, [field.attr for field in fields])

    def key(self, v: T) -> Any:
        return _key_of(self._fields, v)

    def write_json(self, v: T, out: list[str]) -> None:
        object_end(out, _write_fields(self._fields, v, out))

    def read_json(self, j: Any, levels: int) -> T:
        name: str = self._cls.__qualname__
        if self._counted:
            enter_level(levels, name)
            levels -= 1
        fields: tuple[Field, ...] = self._fields
        if type(j) is list:
            if len(j) != len(fields):
                fail(f"expected a `{name}` of {len(fields)} fields, got {len(j)}")
            elements: list[Any] = j
            return self.make(
                *(
                    field.read_element(x, levels)
                    for field, x in zip(fields, elements, strict=True)
                )
            )
        values: list[Any] = [None if field.is_optional else UNSET for field in fields]
        seen: list[bool] = [False] * len(fields)
        for key, x in expect_object(j, name):
            index: int | None = self._by_name.get(key)
            if index is None:
                continue
            if seen[index]:
                fail(f"a repeated field `{key}`")
            seen[index] = True
            field: Field = fields[index]
            if x is None and field.is_optional and not field.is_some:
                continue
            value: Any = field.codec.read_json(x, levels)
            values[index] = Some(value) if field.is_some else value
        for field, value in zip(fields, values, strict=True):
            if value is UNSET:
                fail(f"a missing field `{field.name}`")
        return self.make(*values)


class MessageCodec[M: Message](PacketCodec[M]):
    """A message: its tags, its end list and its fields, or no bytes when it has no fields.

    - Its JSON is an object of its known fields, and then of its unknown fields by tag.
    - An unknown field is the text of its tag and the base-64 of its value.
    - A value to encode without unknown fields needn't have them. (ex: a builder)
    - Generated code reads the known fields as bits, which are `tag - 1` for a tag up to 64, and
      then from 64 for the known tags above it.
    """

    __slots__ = (
        "_bits",
        "_by_name",
        "_by_tag",
        "_fields",
        "_low_bits",
        "_tags",
        "make",
    )

    make: Callable[..., M]
    """Makes a value from the values of its fields, as they are declared, and its unknown fields."""

    def __init__(
        self,
        cls: type[M],
        ref: type[Any],
        *,
        levels: int | None = None,
        counted: bool = False,
    ) -> None:
        super().__init__(cls, ref, None, levels=levels, counted=counted)
        self._fields: tuple[Field, ...] = ()
        self._by_name: dict[str, int] = {}
        self._by_tag: dict[str, int] = {}
        self._tags: dict[int, int] = {}
        self._bits: dict[int, int] = {}
        self._low_bits: int = 0

    def define(self, *fields: Field) -> None:
        """Defines the fields, in the order they are declared."""
        self._fields = fields
        self._by_name = {field.name: index for index, field in enumerate(fields)}
        self._by_tag = {str(field.tag): index for index, field in enumerate(fields)}
        self._tags = {field.tag: index for index, field in enumerate(fields)}
        high_tags: list[int] = sorted(tag for tag in self._tags if tag > 64)
        self._bits = {tag: 1 << (tag - 1) for tag in self._tags if tag <= 64}
        self._low_bits = sum(self._bits.values())
        self._bits.update({tag: 1 << bit for bit, tag in enumerate(high_tags, 64)})
        self.make = _maker(
            self._cls, [*(field.attr for field in fields), "unknown_fields"]
        )

    def split(
        self, b: bytes, s: int, e: int
    ) -> tuple[int, Iterator[tuple[int, int]], tuple[UnknownField, ...]]:
        """Splits the fields of the message from `s` to `e` into the known and the unknown ones.

        - Returns the bits of the known fields, the start and the end of each, and the unknown fields.
        """
        if s == e:
            return 0, iter(()), ()
        if 10 <= e - s <= MAX_LEN:
            high, bits = _MESSAGE_HEAD.unpack_from(b, s)
            if high == 0 and bits and bits | self._low_bits == self._low_bits:
                ends: int = s + 10
                count: int = bits.bit_count() - 1
                first: int = ends + 4 * count
                if first <= e:
                    bounds: list[int] = [
                        first,
                        *[ends + end for end in _ENDS[count].unpack_from(b, ends)],
                        e,
                    ]
                    if bounds == sorted(bounds):
                        return bits, itertools.pairwise(bounds), ()
        # the rest are the messages with a high tag, an unknown field or an error
        bits = 0
        spans: list[tuple[int, int]] = []
        unknown: list[UnknownField] = []
        for tag, fs, fe in message_fields(b, s, e):
            bit: int | None = self._bits.get(tag)
            if bit is None:
                unknown.append(UnknownField(tag, b[fs:fe]))
            else:
                bits |= bit
                spans.append((fs, fe))
        return bits, iter(spans), tuple(unknown)

    def encode(self, v: M, out: bytearray, levels: int) -> None:
        if self._counted:
            check_encode_level(levels)
        if not getattr(v, "unknown_fields", ()):
            self.encode_fields(v, out, levels)
            return
        unknown: list[UnknownField] = self._unknown_fields(v)
        known: bytearray = bytearray()
        self.encode_fields(v, known, levels)
        data: bytes = bytes(known)
        entries: list[tuple[int, bytes]] = [
            (tag, data[s:e]) for tag, s, e in message_fields(data, 0, len(data))
        ]
        entries.extend(unknown)
        entries.sort(key=_tag)
        writer: MessageWriter = MessageWriter(out, [tag for tag, _ in entries])
        for _, value in entries:
            out += value
            writer.end()
        writer.finish()

    def encode_fields(self, v: M, out: bytearray, levels: int) -> None:
        """Encodes the known fields of the message, which has none unless this is overridden."""

    def _unknown_fields(self, v: M) -> list[UnknownField]:
        """Gets the unknown fields by tag, which are not tags the message knows."""
        unknown: list[UnknownField] = sorted(getattr(v, "unknown_fields", ()), key=_tag)
        last: int = 0
        for tag, _ in unknown:
            if tag <= last or tag > 0xFFFF or str(tag) in self._by_tag:
                encode_error(
                    Reason.INVALID_MESSAGE, f"an unknown field with the tag {tag}"
                )
            last = tag
        return unknown

    def key(self, v: M) -> Any:
        return encode_value(self, v)

    def write_json(self, v: M, out: list[str]) -> None:
        start: int = _write_fields(self._fields, v, out)
        for tag, value in self._unknown_fields(v):
            out.append(f',"{tag}":"{base64_text(value)}"')
        object_end(out, start)

    def read_json(self, j: Any, levels: int) -> M:
        name: str = self._cls.__qualname__
        if self._counted:
            enter_level(levels, name)
            levels -= 1
        fields: tuple[Field, ...] = self._fields
        values: list[Any] = [None] * len(fields)
        seen: list[bool] = [False] * len(fields)
        unknown: list[UnknownField] = []
        for key, x in expect_object(j, name):
            value: Any
            index: int | None = self._by_name.get(key)
            if index is not None:
                if seen[index]:
                    fail(f"a repeated field `{fields[index].name}`")
                seen[index] = True
                if x is None and not fields[index].is_some:
                    continue
                value = fields[index].codec.read_json(x, levels)
            else:
                index = self._by_tag.get(key)
                if index is None:
                    add_unknown_json(unknown, key, x)
                    continue
                if seen[index]:
                    fail(f"a repeated field `{fields[index].name}`")
                seen[index] = True
                value = json_encoded(fields[index].codec, x, levels)
            values[index] = Some(value) if fields[index].is_some else value
        return self.make(*values, unknown_fields(unknown))


class Case:
    """A case of a variant."""

    __slots__ = ("cls", "codec", "name", "tag", "tag_bytes")

    name: str
    """The name in the schema."""

    tag: int
    """The tag number."""

    cls: Callable[..., Any]
    """The class of the case."""

    codec: Codec[Any] | None
    """The codec of the value, or `None` for a case without one."""

    tag_bytes: bytes
    """The encoded tag number."""

    def __init__(
        self,
        name: str,
        tag: int,
        cls: Callable[..., Any],
        codec: Codec[Any] | None = None,
    ) -> None:
        self.name = name
        self.tag = tag
        self.cls = cls
        self.codec = codec
        self.tag_bytes = _U16.pack(tag)


class VariantCodec[V](PacketCodec[V]):
    """A variant: the `u16` of the tag number of its case, and the value of the case.

    - A case it doesn't know is kept as its tag number and its encoded value.
    - Its JSON is an object of the name of its case and its value, or the name of a case without
      one.
    - An unknown case is the text of its tag and the base-64 of its value.
    """

    __slots__ = ("_by_class", "_by_name", "_by_tag", "_unrecognized")

    def __init__(
        self,
        cls: type[V],
        unrecognized: Callable[[int, bytes], V],
        ref: type[Any],
        *,
        levels: int | None = None,
        counted: bool = False,
    ) -> None:
        super().__init__(
            cls, ref, None, is_variant=True, levels=levels, counted=counted
        )
        self._unrecognized: Callable[[int, bytes], V] = unrecognized
        self._by_tag: dict[int, Case] = {}
        self._by_name: dict[str, Case] = {}
        self._by_class: dict[object, Case] = {}
        if isinstance(unrecognized, type):
            register(self, unrecognized)

    def define(self, *cases: Case) -> None:
        """Defines the cases."""
        for case in cases:
            self._by_tag[case.tag] = case
            self._by_name[case.name] = case
            self._by_class[case.cls] = case
            if isinstance(case.cls, type):
                register(self, case.cls)

    def decode(self, b: bytes, s: int, e: int, levels: int) -> V:
        if self._counted:
            check_level(levels)
            levels -= 1
        if e - s < 2:
            decode_error(Reason.TOO_SHORT, f"expected at least 2 bytes, got {e - s}")
        if e - s > MAX_LEN:
            decode_error(Reason.TOO_LARGE)
        tag: int = _U16.unpack_from(b, s)[0]
        case: Case | None = self._by_tag.get(tag)
        if case is None:
            if tag == 0:
                decode_error(Reason.INVALID_VARIANT)
            return self._unrecognized(tag, b[s + 2 : e])
        if case.codec is None:
            check_size(s + 2, e, 0)
            value: V = case.cls()
            return value
        decoded: V = case.cls(case.codec.decode(b, s + 2, e, levels))
        return decoded

    def encode(self, v: V, out: bytearray, levels: int) -> None:
        if self._counted:
            check_encode_level(levels)
            levels -= 1
        case: Case | None = self._by_class.get(type(v))
        start: int = len(out)
        if case is None and isinstance(v, self._ref):
            ref: Any = v
            case = self._by_tag.get(ref.tag)
            if case is None:
                out += ref._m
                return
        if case is None:
            tag, value = self._unrecognized_parts(v)
            out += _U16.pack(tag)
            out += value
        else:
            out += case.tag_bytes
            if case.codec is not None:
                case_value: Any = v
                case.codec.encode(case_value.value, out, levels)
        check_len(out, start)

    def _unrecognized_parts(self, v: V) -> tuple[int, bytes]:
        """Gets the tag number and the encoded value of a case the variant doesn't know."""
        if type(v) is not self._unrecognized:
            raise TypeError(
                f"`{type(v).__qualname__}` isn't a case of `{self._cls.__qualname__}`"
            )
        unrecognized: Any = v
        tag: int = unrecognized.tag
        if not 1 <= tag <= 0xFFFF or tag in self._by_tag:
            encode_error(
                Reason.INVALID_VARIANT, f"an unrecognized case with the tag {tag}"
            )
        value: bytes = unrecognized.value
        return tag, value

    def key(self, v: V) -> Any:
        return encode_value(self, v)

    def write_json(self, v: V, out: list[str]) -> None:
        case: Case | None = self._by_class.get(type(v))
        if case is None:
            tag, value = self._unrecognized_parts(v)
            out.append(f'{{"{tag}":"{base64_text(value)}"}}')
        elif case.codec is None:
            out.append(json_string(case.name))
        else:
            out.append(f"{{{json_string(case.name)}:")
            case_value: Any = v
            case.codec.write_json(case_value.value, out)
            out.append("}")

    def read_json(self, j: Any, levels: int) -> V:
        name: str = self._cls.__qualname__
        if self._counted:
            enter_level(levels, name)
            levels -= 1
        if type(j) is str:
            text: str = j
            case: Case | None = self._by_name.get(text)
            if case is None or case.codec is not None:
                fail(f"an unknown case {json_string(text)}")
            empty_case: V = case.cls()
            return empty_case
        entries: JsonObject = expect_object(j, name)
        if not entries:
            fail(f"a `{name}` without a case")
        if len(entries) > 1:
            fail(f"a `{name}` with more than one case")
        key, x = entries[0]
        case = self._by_name.get(key)
        if case is not None:
            if case.codec is None:
                if x is not None:
                    fail(f"expected null, got {describe(x)}")
                result: V = case.cls()
                return result
            read: V = case.cls(case.codec.read_json(x, levels))
            return read
        tag: int | None = tag_from_text(key)
        if tag is None:
            fail(f"an unknown case {json_string(key)}")
        data: bytes = encoded_bytes(x)
        case = self._by_tag.get(tag)
        if case is None:
            return self._unrecognized(tag, data)
        if case.codec is None:
            if data:
                fail(f"expected no bytes, got {len(data)}")
            no_value: V = case.cls()
            return no_value
        decoded: V = case.cls(case.codec.decode(data, 0, len(data), levels))
        return decoded


def _tag(field: tuple[int, bytes]) -> int:
    return field[0]


def message_fields(b: Buffer, s: int, e: int) -> list[tuple[int, int, int]]:
    """Gets the tag, the start and the end of each field of the message from `s` to `e`."""
    if s == e:
        return []
    if e - s < 10:
        decode_error(Reason.TOO_SHORT, f"expected at least 10 bytes, got {e - s}")
    high, bits = _MESSAGE_HEAD.unpack_from(b, s)
    if high > 65_535 - 64:
        decode_error(Reason.INVALID_MESSAGE)
    tags: list[int] = []
    while bits:
        low: int = bits & -bits
        tags.append(low.bit_length())
        bits ^= low
    count: int = len(tags) + high
    if count == 0:
        decode_error(Reason.INVALID_MESSAGE)
    ends: int = s + 10 + 2 * high
    first: int = ends + 4 * (count - 1)
    if first > e:
        decode_error(
            Reason.TOO_SHORT, f"expected at least {first - s} bytes, got {e - s}"
        )
    if e - s > MAX_LEN:
        decode_error(Reason.TOO_LARGE)
    if high:
        high_tags: tuple[int, ...] = struct.unpack_from(f"<{high}H", b, s + 10)
        last: int = 64
        for tag in high_tags:
            if tag <= last:
                decode_error(Reason.INVALID_MESSAGE)
            last = tag
        tags.extend(high_tags)
    fields: list[tuple[int, int, int]] = []
    start: int = first
    for index, tag in enumerate(tags):
        end: int = (
            e if index + 1 == count else ends + _U32.unpack_from(b, ends + 4 * index)[0]
        )
        if end < start or end > e:
            decode_error(Reason.INVALID_END)
        fields.append((tag, start, end))
        start = end
    return fields


def all_unknown(b: bytes, s: int, e: int) -> tuple[UnknownField, ...]:
    """Gets the fields of the message from `s` to `e`, whose type knows none of them."""
    return tuple(UnknownField(tag, b[fs:fe]) for tag, fs, fe in message_fields(b, s, e))


_U32: Final = struct.Struct("<I")


def start_message(out: bytearray, bits: int, tags: Sequence[int] = ()) -> int:
    """Makes room for the header of a message, and gets where it starts.

    - The `bits` are the tags up to 64 of its fields, and the `tags` are the ones above 64.
    """
    start: int = len(out)
    if tags:
        out += bytes(6 + 4 * bits.bit_count() + 6 * len(tags))
    else:
        out += _ROOMS[bits.bit_count()]
    return start


def end_message(
    out: bytearray, start: int, bits: int, ends: list[int], tags: Sequence[int] = ()
) -> None:
    """Writes the header at `start` of a message, whose fields end at the `ends` in `out`."""
    if not ends:
        return
    if len(out) - start > MAX_LEN:
        encode_error(Reason.TOO_LARGE)
    ends.pop()
    first: int = start + 10 + 2 * len(tags)
    if tags:
        struct.pack_into(
            f"<HQ{len(tags)}H{len(ends)}I",
            out,
            start,
            len(tags),
            bits,
            *tags,
            *[end - first for end in ends],
        )
    else:
        _HEADERS[len(ends)].pack_into(
            out, start, 0, bits, *[end - first for end in ends]
        )


class MessageWriter:
    """A writer of a message, which writes its tags and its end list before its fields."""

    __slots__ = ("_ends", "_ends_at", "_out", "_start")

    def __init__(self, out: bytearray, tags: list[int]) -> None:
        self._out: bytearray = out
        self._start: int = len(out)
        self._ends: list[int] = []
        self._ends_at: int = 0
        if not tags:
            return
        bits: int = 0
        high: list[int] = []
        for tag in tags:
            if tag <= 64:
                bits |= 1 << (tag - 1)
            else:
                high.append(tag)
        out += _MESSAGE_HEAD.pack(len(high), bits)
        if high:
            out += struct.pack(f"<{len(high)}H", *high)
        self._ends_at = len(out)
        out += bytes(4 * (len(tags) - 1))

    def end(self) -> None:
        """Ends the field that was just written."""
        self._ends.append(len(self._out) - self._ends_at)

    def finish(self) -> None:
        """Writes the ends of the fields."""
        ends: list[int] = self._ends
        if len(ends) > 1:
            struct.pack_into(f"<{len(ends) - 1}I", self._out, self._ends_at, *ends[:-1])
        check_len(self._out, self._start)


def invalid_bits() -> NoReturn:
    """Fails on a bit of a struct that is set but not used."""
    decode_error(Reason.INVALID_BIT_PADDING)


def zeros(b: bytes, s: int, e: int) -> Any:
    """Gets the `None` of an absent field, whose bytes must be zeros."""
    if b.count(0, s, e) != e - s:
        decode_error(Reason.INVALID_OPTIONAL)
    return None


def empty(s: int, e: int) -> Any:
    """Gets the `None` of an absent field, whose entry must be empty."""
    if s != e:
        decode_error(Reason.INVALID_OPTIONAL)
    return None


def bit(bits: int, presence: int, value: int) -> bool | None:
    """Gets the optional `bool` of the `presence` bit and the `value` bit."""
    if bits & presence:
        return bits & value != 0
    if bits & value:
        decode_error(Reason.INVALID_OPTIONAL)
    return None


def tail(t: int, e: int, ends: tuple[int, ...]) -> list[int]:
    """Gets where each entry of the tail of a struct starts, and where the last ends.

    - The end list starts at `t`, and the struct ends at `e`.
    - An end is from the start of the end list, and is at least the end before it.
    """
    if not ends:
        return [t, e]
    size: int = 4 * len(ends)
    if not (
        size <= ends[0] and ends[-1] <= e - t and all(map(operator.le, ends, ends[1:]))
    ):
        decode_error(Reason.INVALID_END)
    return [t + size, *(t + end for end in ends), e]


class Unset(enum.Enum):
    """The value of a field of a struct before it is read from JSON."""

    UNSET = enum.auto()


UNSET: Final = Unset.UNSET


def json_encoded[T](codec: Codec[T], j: Any, levels: int) -> T:
    """Reads a value from the base-64 text of its encoded bytes."""
    data: bytes = encoded_bytes(j)
    return codec.decode(data, 0, len(data), levels)


def encoded_bytes(j: Any) -> bytes:
    """Gets the encoded bytes of the base-64 text `j`."""
    if type(j) is not str:
        fail(f"expected base-64 text, got {describe(j)}")
    data: bytes | None = base64_from_text(j)
    if data is None:
        fail(f"expected base-64 text, got {json_string(j)}")
    return data


def add_unknown_json(unknown: list[UnknownField], key: str, j: Any) -> None:
    """Adds the unknown field of the JSON entry, when its `key` is a tag number."""
    tag: int | None = tag_from_text(key)
    if tag is None:
        return
    unknown.append(UnknownField(tag, encoded_bytes(j)))


def unknown_fields(unknown: list[UnknownField]) -> tuple[UnknownField, ...]:
    """Gets the unknown fields read from JSON, sorted by tag, rejecting duplicate tags."""
    if len(unknown) < 2:
        return tuple(unknown)
    ordered: list[UnknownField] = sorted(unknown, key=_tag)
    for left, right in itertools.pairwise(ordered):
        if left.tag == right.tag:
            fail(f"a repeated field `{left.tag}`")
    return tuple(ordered)
