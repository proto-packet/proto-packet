"""The forms of the encoded bytes of a struct, a message & a variant: `Ref`, `Mut` & `Buf`."""

from __future__ import annotations

import struct
from collections.abc import Buffer
from typing import Any, ClassVar, Final, Self

from proto_packet._codec import MAX_LEN, MAX_NESTED_LEVELS, Codec
from proto_packet._errors import EncodeError, Reason
from proto_packet._packet import (
    Field,
    MessageCodec,
    MessageWriter,
    PacketCodec,
    StructCodec,
    UnknownField,
    VariantCodec,
    encode_value,
    message_fields,
)
from proto_packet._values import Some

_U16: Final = struct.Struct("<H")
_U32: Final = struct.Struct("<I")
_MESSAGE_HEAD: Final = struct.Struct("<HQ")


def _encoded(codec: Codec[Any], value: Any) -> bytearray:
    """Encodes the `value` of a field or a case, which is a level below its struct."""
    out: bytearray = bytearray()
    try:
        codec.encode(value, out, MAX_NESTED_LEVELS - 1)
    except (struct.error, OverflowError) as error:
        raise EncodeError(Reason.OUT_OF_RANGE, str(error)) from None
    return out


def _set_bit(m: memoryview, bit: int, value: bool) -> None:
    """Sets the `bit` of `m` to the `value`."""
    mask: int = 1 << (bit & 7)
    m[bit >> 3] = m[bit >> 3] | mask if value else m[bit >> 3] & ~mask


def _owned(codec: PacketCodec[Any], source: object) -> memoryview:
    """Gets a view of new bytes of the `source`: valid bytes, or any value with the fields.

    - A `Ref` of the type is copied, & any other value is encoded.
    """
    if isinstance(source, Ref) and source._codec is codec:
        return memoryview(bytearray(source._m))
    if isinstance(source, Buffer):
        data: bytes = bytes(source)
        codec.decode(data, 0, len(data), MAX_NESTED_LEVELS)
        return memoryview(bytearray(data))
    return memoryview(bytearray(encode_value(codec, source)))


class Ref[T]:
    """The encoded bytes of a struct, a message or a variant, read in place.

    - Its bytes are checked like they are decoded when it is created, so a getter never fails.
    - It keeps `bytes` it is created from, & copies any other bytes once.
    - It equals a `Ref` of the same bytes, & a value it decodes to.
    """

    __slots__ = ("_m",)

    _codec: ClassVar[PacketCodec[Any]]
    _m: memoryview

    def __init__(self, data: Buffer) -> None:
        """Creates the `Ref` of the encoded `data`.

        - Raises `DecodeError` if the `data` isn't the one encoding of a value.
        """
        b: bytes = data if type(data) is bytes else bytes(data)
        self._codec.decode(b, 0, len(b), MAX_NESTED_LEVELS)
        self._m = memoryview(b)

    @classmethod
    def _at(cls, m: memoryview) -> Self:
        """Creates the `Ref` of the valid bytes `m`, without checking them."""
        ref: Self = cls.__new__(cls)
        ref._m = m
        return ref

    def decode(self) -> T:
        """Decodes the value."""
        m: memoryview = self._m
        value: T = self._codec.decode(m.tobytes(), 0, len(m), MAX_NESTED_LEVELS)
        return value

    def encode(self) -> bytes:
        """Gets a copy of the encoded bytes."""
        return self._m.tobytes()

    def __bytes__(self) -> bytes:
        return self._m.tobytes()

    def __eq__(self, other: object) -> bool:
        if isinstance(other, Ref):
            return other._codec is self._codec and other._m == self._m
        if isinstance(other, self._codec._cls):
            return bool(self.decode() == other)
        return NotImplemented

    def __repr__(self) -> str:
        return f"{type(self).__qualname__}({self.decode()!r})"


class StructRef[T](Ref[T]):
    """The encoded bytes of a struct, read in place."""

    __slots__ = ()

    _codec: ClassVar[StructCodec[Any]]

    def _entry(self, index: int) -> tuple[int, int]:
        """Gets the start & the end of the entry of the tail with the `index`."""
        codec: StructCodec[Any] = self._codec
        m: memoryview = self._m
        t: int = codec._ends
        last: int = codec._entries - 1
        s: int = (
            t + 4 * last
            if index == 0
            else t + _U32.unpack_from(m, t + 4 * index - 4)[0]
        )
        e: int = len(m) if index == last else t + _U32.unpack_from(m, t + 4 * index)[0]
        return s, e

    def _get(self, index: int) -> Any:
        """Reads the field with the `index`."""
        field: Field = self._codec._fields[index]
        m: memoryview = self._m
        flag: int | None = field.flag
        if flag is not None and not m[flag >> 3] >> (flag & 7) & 1:
            return None
        if field.bit is not None:
            return m[field.bit >> 3] >> (field.bit & 7) & 1 == 1
        if field.at is not None:
            s: int = field.at
            e: int = s + (field.codec.size or 0)
            if field.is_optional and flag is None and not any(m[s:e]):
                return None
        else:
            s, e = self._entry(field.entry or 0)
            if field.is_optional and flag is None and s == e:
                return None
        value: Any = field.codec.read(m, s, e)
        return Some(value) if field.is_some else value


class StructMut[T](StructRef[T]):
    """The encoded bytes of a struct in a buffer that can change, whose fixed-size fields are set.

    - A field is set in place, so the buffer stays the one encoding of a value.
    """

    __slots__ = ()

    def __init__(self, data: Buffer) -> None:
        """Creates the `Mut` of the encoded `data`, which can change.

        - Raises `DecodeError` if the `data` isn't the one encoding of a value.
        - Raises `TypeError` if the `data` can't change.
        """
        m: memoryview = memoryview(data).cast("B")
        if m.readonly:
            raise TypeError("a `Mut` needs bytes that can change")
        self._codec.decode(m.tobytes(), 0, len(m), MAX_NESTED_LEVELS)
        self._m = m

    def _set(self, index: int, value: Any) -> None:
        """Sets the fixed-size field with the `index` to the `value`, in place.

        - Raises `EncodeError` if the value is out of the range of its type.
        """
        field: Field = self._codec._fields[index]
        m: memoryview = self._m
        present: bool = value is not None or not field.is_optional
        if field.bit is not None:
            if field.flag is not None:
                _set_bit(m, field.flag, present)
            _set_bit(m, field.bit, present and bool(value))
            return
        s: int = field.at or 0
        e: int = s + (field.codec.size or 0)
        if present:
            m[s:e] = _encoded(field.codec, value.value if field.is_some else value)
        else:
            m[s:e] = bytes(e - s)
        if field.flag is not None:
            _set_bit(m, field.flag, present)


class StructBuf[T, V](StructMut[T]):
    """The owned encoded bytes of a struct, whose fields are set.

    - A field is set in place if its size can't change, & else the bytes are written again.
    - A `Ref` got from it isn't kept up to date once a field is set.
    """

    __slots__ = ()

    def __init__(self, source: Buffer | V) -> None:
        """Creates the `Buf` of the encoded bytes, or of any value with the fields.

        - Raises `DecodeError` if the bytes aren't the one encoding of a value.
        - Raises `EncodeError` if the value is out of the range of its type.
        """
        self._m = _owned(self._codec, source)

    def _set(self, index: int, value: Any) -> None:
        """Sets the field with the `index` to the `value`.

        - Raises `EncodeError` if the value is out of the range of its type.
        """
        field: Field = self._codec._fields[index]
        if field.entry is None:
            super()._set(index, value)
            return
        present: bool = value is not None or not field.is_optional
        data: bytes | bytearray = b""
        if present:
            data = _encoded(field.codec, value.value if field.is_some else value)
        s, e = self._entry(field.entry)
        m: memoryview = self._m
        if len(data) == e - s:
            m[s:e] = data
        else:
            out: bytearray = bytearray(m[:s])
            out += data
            out += m[e:]
            if len(out) > MAX_LEN:
                raise EncodeError(Reason.TOO_LARGE)
            delta: int = len(data) - (e - s)
            t: int = self._codec._ends
            for at in range(t + 4 * field.entry, t + 4 * self._codec._entries - 4, 4):
                _U32.pack_into(out, at, _U32.unpack_from(out, at)[0] + delta)
            m = self._m = memoryview(out)
        if field.flag is not None:
            _set_bit(m, field.flag, present)


def _message_entry(m: memoryview, tag: int) -> tuple[int, int] | None:
    """Gets the start & the end of the field of the valid message `m` with the `tag`."""
    if not m:
        return None
    high, bits = _MESSAGE_HEAD.unpack_from(m, 0)
    low: int = bits.bit_count()
    if tag <= 64:
        if not bits >> (tag - 1) & 1:
            return None
        index: int = (bits & ((1 << (tag - 1)) - 1)).bit_count()
    else:
        first: int = 0
        end: int = high
        while True:
            if first == end:
                return None
            mid: int = (first + end) // 2
            other: int = _U16.unpack_from(m, 10 + 2 * mid)[0]
            if other < tag:
                first = mid + 1
            elif tag < other:
                end = mid
            else:
                break
        index = low + mid
    last: int = low + high - 1
    ends: int = 10 + 2 * high
    s: int = (
        ends + 4 * last
        if index == 0
        else ends + _U32.unpack_from(m, ends + 4 * index - 4)[0]
    )
    e: int = (
        len(m) if index == last else ends + _U32.unpack_from(m, ends + 4 * index)[0]
    )
    return s, e


class MessageRef[T](Ref[T]):
    """The encoded bytes of a message, read in place.

    - A field is found by its tag in the header, so only the fields that are read are read.
    """

    __slots__ = ()

    _codec: ClassVar[MessageCodec[Any]]

    def _get(self, index: int) -> Any:
        """Reads the field with the `index`."""
        field: Field = self._codec._fields[index]
        bounds: tuple[int, int] | None = _message_entry(self._m, field.tag)
        if bounds is None:
            return None
        value: Any = field.codec.read(self._m, *bounds)
        return Some(value) if field.is_some else value

    @property
    def unknown_fields(self) -> tuple[UnknownField, ...]:
        """The fields the message doesn't know, by tag."""
        m: memoryview = self._m
        tags: frozenset[int] = self._codec._tags
        return tuple(
            UnknownField(tag, m[s:e].tobytes())
            for tag, s, e in message_fields(m, 0, len(m))
            if tag not in tags
        )


class MessageBuf[T, V](MessageRef[T]):
    """The owned encoded bytes of a message, whose fields are set.

    - A field is set in place if its size is the same, & else the bytes are written again.
    - A field set to `None` is removed.
    - A `Ref` got from it isn't kept up to date once a field is set.
    """

    __slots__ = ()

    def __init__(self, source: Buffer | V) -> None:
        """Creates the `Buf` of the encoded bytes, or of any value with the fields.

        - Raises `DecodeError` if the bytes aren't the one encoding of a value.
        - Raises `EncodeError` if the value is out of the range of its type.
        """
        self._m = _owned(self._codec, source)

    def _set(self, index: int, value: Any) -> None:
        """Sets the field with the `index` to the `value`, or removes it when it is `None`.

        - Raises `EncodeError` if the value is out of the range of its type.
        """
        field: Field = self._codec._fields[index]
        m: memoryview = self._m
        data: bytearray | None = None
        if value is not None:
            data = _encoded(field.codec, value.value if field.is_some else value)
        bounds: tuple[int, int] | None = _message_entry(m, field.tag)
        if bounds is None and data is None:
            return
        if (
            bounds is not None
            and data is not None
            and len(data) == bounds[1] - bounds[0]
        ):
            m[bounds[0] : bounds[1]] = data
            return
        entries: list[tuple[int, Buffer]] = [
            (tag, m[s:e])
            for tag, s, e in message_fields(m, 0, len(m))
            if tag != field.tag
        ]
        if data is not None:
            entries.append((field.tag, data))
            entries.sort(key=_tag)
        out: bytearray = bytearray()
        writer: MessageWriter = MessageWriter(out, [tag for tag, _ in entries])
        for _, entry in entries:
            out += entry
            writer.end()
        writer.finish()
        self._m = memoryview(out)


def _tag(entry: tuple[int, Buffer]) -> int:
    return entry[0]


class VariantRef[T](Ref[T]):
    """The encoded bytes of a variant, read in place."""

    __slots__ = ()

    _codec: ClassVar[VariantCodec[Any]]

    @property
    def tag(self) -> int:
        """The tag number of the case."""
        tag: int = _U16.unpack_from(self._m, 0)[0]
        return tag

    @property
    def value(self) -> Any:
        """The value of the case: `None` for a case without one, & the bytes of an unknown case."""
        m: memoryview = self._m
        case: Any = self._codec._by_tag.get(_U16.unpack_from(m, 0)[0])
        if case is None:
            return m[2:].toreadonly()
        if case.codec is None:
            return None
        return case.codec.read(m, 2, len(m))

    def _case(self, tag: int) -> Any:
        """Reads the value of the case with the `tag`, or gets `None` for another case.

        - A value of an optional type is in a `Some`.
        """
        m: memoryview = self._m
        if _U16.unpack_from(m, 0)[0] != tag:
            return None
        codec: Codec[Any] = self._codec._by_tag[tag].codec or _NO_VALUE
        value: Any = codec.read(m, 2, len(m))
        return Some(value) if codec.is_optional else value


class _NoValue(Codec[None]):
    """The value of a case without one."""

    __slots__ = ()

    def read(self, m: memoryview, s: int, e: int) -> Any:
        return None


_NO_VALUE: Final = _NoValue(0)


class VariantBuf[T, V](VariantRef[T]):
    """The owned encoded bytes of a variant, whose case is set.

    - A case is set in place if its size is the same, & else the bytes are written again.
    - A `Ref` got from it isn't kept up to date once a case is set.
    """

    __slots__ = ()

    def __init__(self, source: Buffer | V) -> None:
        """Creates the `Buf` of the encoded bytes, or of any case of the variant.

        - Raises `DecodeError` if the bytes aren't the one encoding of a value.
        - Raises `EncodeError` if the value is out of the range of its type.
        """
        self._m = _owned(self._codec, source)

    def _set_case(self, tag: int, value: Any) -> None:
        """Sets the case with the `tag` & its `value`, which is `None` for a case without one.

        - Raises `EncodeError` if the value is out of the range of its type.
        """
        case: Any = self._codec._by_tag[tag]
        out: bytearray = bytearray(case.tag_bytes)
        if case.codec is not None:
            out += _encoded(case.codec, value)
        if len(out) > MAX_LEN:
            raise EncodeError(Reason.TOO_LARGE)
        if len(out) == len(self._m):
            self._m[:] = out
        else:
            self._m = memoryview(out)
