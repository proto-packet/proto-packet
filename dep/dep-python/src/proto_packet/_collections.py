"""The codecs of bytes, bitsets, lists, arrays, sets, maps and optional values."""

from __future__ import annotations

import itertools
import operator
import struct
from collections.abc import Mapping, Sequence
from typing import Any, Final

from proto_packet._codec import (
    MAX_LEN,
    U8,
    Codec,
    check_header,
    check_len,
    check_size,
    decode_error,
    encode_error,
)
from proto_packet._errors import Reason
from proto_packet._json import JsonObject, describe, expect_list, fail, json_string
from proto_packet._text import base64_decoded_len, base64_from_text, base64_text
from proto_packet._values import FrozenMap, Some
from proto_packet._views import BitsRef, ListRef, MapRef, SetRef, array_view, bits_count

_U32: Final = struct.Struct("<I")

_BYTE_BITS: Final = tuple(
    tuple(bool(byte >> bit & 1) for bit in range(8)) for byte in range(256)
)
"""The bits of each byte, from its least significant bit."""

_BITS_BYTE: Final = {bits: byte for byte, bits in enumerate(_BYTE_BITS)}
"""The byte of each 8 bits, from its least significant bit."""

_FALSE_BITS: Final = (False,) * 8


def bits_of(b: bytes, s: int, e: int) -> tuple[bool, ...]:
    """Gets the bits of the bytes from `s` to `e`, from the least significant bit of each."""
    return tuple(itertools.chain.from_iterable(map(_BYTE_BITS.__getitem__, b[s:e])))


def bits_bytes(bits: tuple[bool, ...]) -> bytes:
    """Gets the bytes of the `bits`, whose count is a multiple of 8."""
    try:
        return bytes(
            map(
                _BITS_BYTE.__getitem__,
                (bits[a : a + 8] for a in range(0, len(bits), 8)),
            )
        )
    except (KeyError, TypeError):
        encode_error(Reason.OUT_OF_RANGE, "a bit that isn't a `bool`")


def check_increasing(keys: Sequence[Any]) -> bool:
    """Checks if the `keys` are strictly increasing."""
    return all(map(operator.lt, keys, keys[1:]))


def entry_bounds(b: bytes, t: int, e: int, count: int) -> list[int]:
    """Gets where each of the `count` entries starts, and where the last ends.

    - The end list starts at `t`, and the entries end at `e`.
    - An end is from the start of the end list, and is at least the end before it.
    """
    size: int = 4 * (count - 1)
    if e - t < size:
        decode_error(Reason.TOO_SHORT, f"expected at least {size} bytes, got {e - t}")
    if count == 1:
        return [t, e]
    ends: tuple[int, ...] = struct.unpack_from(f"<{count - 1}I", b, t)
    if not (size <= ends[0] and ends[-1] <= e - t and check_order(ends)):
        decode_error(Reason.INVALID_END)
    return [t + size, *(t + end for end in ends), e]


def check_order(ends: tuple[int, ...]) -> bool:
    """Checks that each end is at least the end before it."""
    return all(map(operator.le, ends, ends[1:]))


def write_ends(out: bytearray, t: int, ends: list[int]) -> None:
    """Writes the `ends` from the start of the end list at `t`, but the last."""
    if len(ends) > 1:
        struct.pack_into(f"<{len(ends) - 1}I", out, t, *ends[:-1])


def decode_elements[T](
    elem: Codec[T], b: bytes, s: int, e: int, count: int, levels: int
) -> tuple[T, ...]:
    """Decodes the `count` elements of an array, or the values of a map."""
    if elem.is_bit:
        size: int = (count + 7) // 8
        check_size(s, e, size)
        if count % 8 and b[e - 1] >> count % 8:
            decode_error(Reason.INVALID_BIT_PADDING)
        bits: tuple[Any, ...] = bits_of(b, s, e)[:count]
        return bits
    if elem.size is None:
        if count == 0:
            check_size(s, e, 0)
            return ()
        check_header(s, e, 4 * (count - 1))
        bounds: list[int] = entry_bounds(b, s, e, count)
        return tuple(
            elem.decode(b, bounds[i], bounds[i + 1], levels) for i in range(count)
        )
    check_size(s, e, elem.size * count)
    if elem.size == 0:
        return tuple(elem.decode(b, s, s, levels) for _ in range(count))
    return elem.decode_packed(b, s, e, levels)


def encode_elements[T](
    elem: Codec[T], values: Sequence[T], out: bytearray, levels: int
) -> None:
    """Encodes the elements of an array, or the values of a map."""
    if elem.is_bit:
        bits: Any = values
        out += bits_bytes((*bits, *_FALSE_BITS[: -len(values) % 8]))
    elif elem.size is None:
        encode_entries(elem, values, out, levels)
    elif elem.size == 0:
        for value in values:
            elem.encode(value, out, levels)
    else:
        elem.encode_packed(values, out, levels)


def encode_entries[T](
    elem: Codec[T], values: Sequence[T], out: bytearray, levels: int
) -> None:
    """Encodes the values as entries: the end list, and then the values."""
    start: int = len(out)
    out += bytes(4 * (len(values) - 1))
    ends: list[int] = []
    for value in values:
        elem.encode(value, out, levels)
        ends.append(len(out) - start)
    write_ends(out, start, ends)
    check_len(out, start)


def write_json_list[T](elem: Codec[T], values: Sequence[T], out: list[str]) -> None:
    """Writes the JSON array of the `values`."""
    out.append("[")
    for index, value in enumerate(values):
        if index:
            out.append(",")
        elem.write_json(value, out)
    out.append("]")


class BytesCodec(Codec[bytes]):
    """A `[]u8`, whose JSON is its base-64 text."""

    __slots__ = ()

    def __init__(self) -> None:
        super().__init__(None, natural=True)

    def decode(self, b: bytes, s: int, e: int, levels: int) -> bytes:
        return b[s:e]

    def encode(self, v: bytes, out: bytearray, levels: int) -> None:
        out += v

    def read(self, m: memoryview, s: int, e: int) -> Any:
        return m[s:e].toreadonly()

    def write_json(self, v: bytes, out: list[str]) -> None:
        out.append(f'"{base64_text(v)}"')

    def read_json(self, j: Any, levels: int) -> bytes:
        return read_json_bytes(j)


def read_json_bytes(j: Any) -> bytes:
    """Reads bytes from their base-64 text, or from an array of their numbers."""
    if type(j) is str:
        data: bytes | None = base64_from_text(j)
        if data is None:
            fail(f"expected base-64 text, got {json_string(j)}")
        return data
    if type(j) is list:
        return bytes(U8.read_json(byte, 0) for byte in j)
    fail(f"expected base-64 text, got {describe(j)}")


class FixedBytesCodec(Codec[bytes]):
    """A `[N]u8`, whose JSON is its base-64 text."""

    __slots__ = ("_len",)

    def __init__(self, length: int) -> None:
        super().__init__(length, natural=True)
        self._len: int = length

    def decode(self, b: bytes, s: int, e: int, levels: int) -> bytes:
        check_size(s, e, self._len)
        return b[s:e]

    def encode(self, v: bytes, out: bytearray, levels: int) -> None:
        out += self.raw(v)

    def read(self, m: memoryview, s: int, e: int) -> Any:
        return m[s:e].toreadonly()

    def of(self, raw: Any) -> bytes:
        data: bytes = raw
        return data

    def raw(self, v: bytes) -> Any:
        if len(v) != self._len:
            encode_error(
                Reason.INVALID_LENGTH, f"expected {self._len} bytes, got {len(v)}"
            )
        return v if type(v) is bytes else bytes(v)

    def write_json(self, v: bytes, out: list[str]) -> None:
        out.append(f'"{base64_text(self.raw(v))}"')

    def read_json(self, j: Any, levels: int) -> bytes:
        if type(j) is str:
            decoded_len: int | None = base64_decoded_len(j)
            if decoded_len is None:
                fail(f"expected base-64 text, got {json_string(j)}")
            if decoded_len != self._len:
                fail(f"expected {self._len} bytes, got {decoded_len}")
            data: bytes | None = base64_from_text(j)
            if data is None:
                fail(f"expected base-64 text, got {json_string(j)}")
            return data
        if type(j) is list:
            if len(j) != self._len:
                fail(f"expected {self._len} bytes, got {len(j)}")
            return bytes(U8.read_json(byte, 0) for byte in j)
        fail(f"expected base-64 text, got {describe(j)}")


class BitsetCodec(Codec[tuple[bool, ...]]):
    """A `bitset` or a `[]bool`: its bits, a 1 bit, and 0 bits to the end of the byte."""

    __slots__ = ()

    def __init__(self) -> None:
        super().__init__(None, natural=True)

    def decode(self, b: bytes, s: int, e: int, levels: int) -> tuple[bool, ...]:
        if s == e:
            return ()
        last: int = b[e - 1]
        if last == 0 or (last == 1 and e - s == 1):
            decode_error(Reason.INVALID_BIT_PADDING)
        return bits_of(b, s, e)[: 8 * (e - s - 1) + last.bit_length() - 1]

    def encode(self, v: tuple[bool, ...], out: bytearray, levels: int) -> None:
        if v:
            out += bits_bytes((*v, True, *_FALSE_BITS[: -(len(v) + 1) % 8]))

    def read(self, m: memoryview, s: int, e: int) -> Any:
        bits: memoryview = m[s:e]
        return BitsRef(bits, bits_count(bits))

    def write_json(self, v: tuple[bool, ...], out: list[str]) -> None:
        out.append("[" + ",".join("true" if bit else "false" for bit in v) + "]")

    def read_json(self, j: Any, levels: int) -> tuple[bool, ...]:
        return tuple(
            BOOL_JSON.read_json(bit, levels) for bit in expect_list(j, "a bitset")
        )


class _BoolJson(Codec[bool]):
    __slots__ = ()

    def read_json(self, j: Any, levels: int) -> bool:
        if type(j) is not bool:
            fail(f"expected a bool, got {describe(j)}")
        value: bool = j
        return value


BOOL_JSON: Final = _BoolJson(1)


class ListCodec[T](Codec[tuple[T, ...]]):
    """A `[]T`, as a tuple.

    - The elements of a fixed size other than 0 are back to back.
    - Any other list is its count, its end list and its elements, or no bytes when it is empty.
    """

    __slots__ = ("_elem", "_packed")

    def __init__(self, elem: Codec[T]) -> None:
        super().__init__(None, natural=elem.natural)
        self._elem: Codec[T] = elem
        self._packed: bool = bool(elem.size)

    def decode(self, b: bytes, s: int, e: int, levels: int) -> tuple[T, ...]:
        elem: Codec[T] = self._elem
        if elem.is_bit:
            bits: tuple[Any, ...] = BITSET.decode(b, s, e, levels)
            return bits
        if self._packed:
            if (e - s) % (elem.size or 1):
                decode_error(Reason.INVALID_LIST)
            return elem.decode_packed(b, s, e, levels)
        if s == e:
            return ()
        check_header(s, e, 4)
        count: int = _U32.unpack_from(b, s)[0]
        if count == 0:
            decode_error(Reason.INVALID_LIST)
        bounds: list[int] = entry_bounds(b, s + 4, e, count)
        return tuple(
            elem.decode(b, bounds[i], bounds[i + 1], levels) for i in range(count)
        )

    def encode(self, v: tuple[T, ...], out: bytearray, levels: int) -> None:
        elem: Codec[T] = self._elem
        if elem.is_bit:
            bits: Any = v
            BITSET.encode(bits, out, levels)
        elif self._packed:
            elem.encode_packed(v, out, levels)
        elif v:
            start: int = len(out)
            out += _U32.pack(len(v))
            encode_entries(elem, v, out, levels)
            check_len(out, start)

    def read(self, m: memoryview, s: int, e: int) -> Any:
        elem: Codec[T] = self._elem
        if elem.is_bit:
            return BITSET.read(m, s, e)
        if self._packed:
            size: int = elem.size or 1
            return ListRef(elem, m[s:e], (e - s) // size, size, 0)
        if s == e:
            return ListRef(elem, m[s:e], 0, None, 0)
        return ListRef(elem, m[s:e], _U32.unpack_from(m, s)[0], None, 4)

    def key(self, v: tuple[T, ...]) -> Any:
        return v if self.natural else tuple(map(self._elem.key, v))

    def write_json(self, v: tuple[T, ...], out: list[str]) -> None:
        write_json_list(self._elem, v, out)

    def read_json(self, j: Any, levels: int) -> tuple[T, ...]:
        elem: Codec[T] = self._elem
        return tuple(elem.read_json(x, levels) for x in expect_list(j, "a list"))


class ArrayCodec[T](Codec[tuple[T, ...]]):
    """A `[N]T`, as a tuple of `N` elements.

    - The elements of a fixed size are back to back, with a `bool` as a bit.
    - The elements of a variable size are after their end list.
    """

    __slots__ = ("_elem", "_len")

    def __init__(self, elem: Codec[T], length: int) -> None:
        size: int | None = None
        if elem.is_bit:
            size = (length + 7) // 8
        elif elem.size is not None:
            size = elem.size * length
        super().__init__(size, natural=elem.natural)
        self._elem: Codec[T] = elem
        self._len: int = length

    def decode(self, b: bytes, s: int, e: int, levels: int) -> tuple[T, ...]:
        return decode_elements(self._elem, b, s, e, self._len, levels)

    def encode(self, v: tuple[T, ...], out: bytearray, levels: int) -> None:
        encode_elements(self._elem, self._check(v), out, levels)

    def read(self, m: memoryview, s: int, e: int) -> Any:
        return array_view(self._elem, m[s:e], self._len)

    def _check(self, v: tuple[T, ...]) -> tuple[T, ...]:
        if len(v) != self._len:
            encode_error(
                Reason.INVALID_LENGTH, f"expected {self._len} elements, got {len(v)}"
            )
        return v

    def key(self, v: tuple[T, ...]) -> Any:
        return v if self.natural else tuple(map(self._elem.key, v))

    def write_json(self, v: tuple[T, ...], out: list[str]) -> None:
        write_json_list(self._elem, self._check(v), out)

    def read_json(self, j: Any, levels: int) -> tuple[T, ...]:
        elem: Codec[T] = self._elem
        values: list[Any] = expect_list(j, f"an array of {self._len}")
        if len(values) != self._len:
            fail(f"expected an array of {self._len}, got {len(values)} elements")
        return tuple(elem.read_json(x, levels) for x in values)


class SetCodec[T](Codec[frozenset[T]]):
    """A `set<T>`, as a frozen set: a list of strictly increasing elements."""

    __slots__ = ("_elem", "_list")

    def __init__(self, elem: Codec[T]) -> None:
        super().__init__(None)
        self._elem: Codec[T] = elem
        self._list: ListCodec[T] = ListCodec(elem)

    def decode(self, b: bytes, s: int, e: int, levels: int) -> frozenset[T]:
        elements: tuple[T, ...] = self._list.decode(b, s, e, levels)
        keys: Sequence[Any] = (
            elements if self._elem.natural else [*map(self._elem.key, elements)]
        )
        if not check_increasing(keys):
            decode_error(Reason.INVALID_SET)
        return frozenset(elements)

    def encode(self, v: frozenset[T], out: bytearray, levels: int) -> None:
        self._list.encode(self.sorted(v, encode_error), out, levels)

    def read(self, m: memoryview, s: int, e: int) -> Any:
        items: ListRef[T] | BitsRef = self._list.read(m, s, e)
        return SetRef(self._elem, items)

    def sorted(self, v: frozenset[T], error: Any) -> tuple[T, ...]:
        """Gets the elements in order, which fails with the `error` fn on two in the same place."""
        elem: Codec[T] = self._elem
        if elem.natural:
            elements: list[Any] = sorted(v)
            keys: list[Any] = elements
        else:
            pairs: list[tuple[Any, T]] = sorted(
                ((elem.key(x), x) for x in v), key=_first
            )
            keys = [key for key, _ in pairs]
            elements = [x for _, x in pairs]
        if not check_increasing(keys):
            if error is fail:
                fail("a repeated set element")
            error(Reason.INVALID_SET, "two elements in the same place")
        return tuple(elements)

    def key(self, v: frozenset[T]) -> Any:
        return self._list.key(self.sorted(v, encode_error))

    def write_json(self, v: frozenset[T], out: list[str]) -> None:
        write_json_list(self._elem, self.sorted(v, encode_error), out)

    def read_json(self, j: Any, levels: int) -> frozenset[T]:
        elements: tuple[T, ...] = self._list.read_json(j, levels)
        self.sorted(frozenset(elements), fail)
        if len(frozenset(elements)) != len(elements):
            fail("a repeated set element")
        return frozenset(elements)


def _first(entry: tuple[Any, ...]) -> Any:
    return entry[0]


class MapCodec[K, V](Codec[FrozenMap[K, V]]):
    """A `map<K, V>`, as a frozen map.

    - It is the end of its keys, its keys as a list, and its values as an array.
    - Its keys are strictly increasing, and an empty map is no bytes.
    """

    __slots__ = ("_key", "_keys", "_value")

    def __init__(self, key: Codec[K], value: Codec[V]) -> None:
        super().__init__(None)
        self._key: Codec[K] = key
        self._keys: ListCodec[K] = ListCodec(key)
        self._value: Codec[V] = value

    def decode(self, b: bytes, s: int, e: int, levels: int) -> FrozenMap[K, V]:
        if s == e:
            return FrozenMap()
        if e - s < 4:
            decode_error(Reason.TOO_SHORT, f"expected at least 4 bytes, got {e - s}")
        keys_end: int = _U32.unpack_from(b, s)[0]
        if keys_end <= 4 or keys_end > e - s:
            decode_error(Reason.INVALID_MAP)
        keys: tuple[K, ...] = self._keys.decode(b, s + 4, s + keys_end, levels)
        values: tuple[V, ...] = decode_elements(
            self._value, b, s + keys_end, e, len(keys), levels
        )
        if not check_increasing(
            keys if self._key.natural else [*map(self._key.key, keys)]
        ):
            decode_error(Reason.INVALID_MAP)
        return FrozenMap(zip(keys, values, strict=True))

    def encode(self, v: FrozenMap[K, V], out: bytearray, levels: int) -> None:
        if not v:
            return
        keys, values = self.sorted(v, encode_error)
        start: int = len(out)
        out += b"\0\0\0\0"
        self._keys.encode(keys, out, levels)
        keys_end: int = len(out) - start
        if keys_end > MAX_LEN:
            encode_error(Reason.TOO_LARGE)
        _U32.pack_into(out, start, keys_end)
        encode_elements(self._value, values, out, levels)

    def read(self, m: memoryview, s: int, e: int) -> Any:
        if s == e:
            empty: BitsRef = BitsRef(m[s:e], 0)
            return MapRef(self._key, empty, empty)
        keys_end: int = s + _U32.unpack_from(m, s)[0]
        keys: ListRef[K] | BitsRef = self._keys.read(m, s + 4, keys_end)
        values: ListRef[V] | BitsRef = array_view(self._value, m[keys_end:e], len(keys))
        return MapRef(self._key, keys, values)

    def sorted(
        self, v: Mapping[K, V], error: Any
    ) -> tuple[tuple[K, ...], tuple[V, ...]]:
        """Gets the keys and the values in the order of the keys.

        - Fails with the `error` fn on two keys in the same place.
        """
        key: Codec[K] = self._key
        entries: list[tuple[Any, K, V]]
        if key.natural:
            entries = [(k, k, x) for k, x in v.items()]
        else:
            entries = [(key.key(k), k, x) for k, x in v.items()]
        entries.sort(key=_first)
        if not check_increasing([order for order, _, _ in entries]):
            if error is fail:
                fail("a repeated map key")
            error(Reason.INVALID_MAP, "two keys in the same place")
        return tuple(k for _, k, _ in entries), tuple(x for _, _, x in entries)

    def key(self, v: FrozenMap[K, V]) -> Any:
        keys, values = self.sorted(v, encode_error)
        return tuple(
            zip(self._keys.key(keys), map(self._value.key, values), strict=True)
        )

    def write_json(self, v: FrozenMap[K, V], out: list[str]) -> None:
        keys, values = self.sorted(v, encode_error)
        key: Codec[K] = self._key
        value: Codec[V] = self._value
        if key.is_text_key:
            out.append("{")
            for index, (k, x) in enumerate(zip(keys, values, strict=True)):
                out.append(f"{',' if index else ''}{json_string(key.key_text(k))}:")
                value.write_json(x, out)
            out.append("}")
        else:
            out.append("[")
            for index, (k, x) in enumerate(zip(keys, values, strict=True)):
                out.append(",[" if index else "[")
                key.write_json(k, out)
                out.append(",")
                value.write_json(x, out)
                out.append("]")
            out.append("]")

    def read_json(self, j: Any, levels: int) -> FrozenMap[K, V]:
        key: Codec[K] = self._key
        value: Codec[V] = self._value
        entries: list[tuple[K, V]] = []
        if key.is_text_key:
            if not isinstance(j, JsonObject):
                fail(f"expected a map as an object, got {describe(j)}")
            for k, x in j:
                entries.append((key.read_key_text(k), value.read_json(x, levels)))
        else:
            for pair in expect_list(j, "a map"):
                if type(pair) is not list or len(pair) != 2:
                    fail(f"expected a `[key, value]` pair, got {describe(pair)}")
                entries.append(
                    (key.read_json(pair[0], levels), value.read_json(pair[1], levels))
                )
        result: FrozenMap[K, V] = FrozenMap(entries)
        if len(result) != len(entries):
            fail("a repeated map key")
        self.sorted(result, fail)
        return result


class OptionCodec[T](Codec[Any]):
    """An `option<T>`: `None` when it is absent.

    - A present value of an optional type is in a `Some`.
    - An enum or a variant is absent as zeros or as no bytes, which no value of it is.
    - Any other value has a presence byte: 1 and the value, or 0 and zeros or no bytes.
    """

    __slots__ = ("_base", "_byte")

    def __init__(self, base: Codec[T]) -> None:
        size: int | None = base.size
        if not base.is_never_zero and size is not None:
            size += 1
        super().__init__(size, is_never_zero=base.is_never_zero, is_optional=True)
        self._base: Codec[T] = base
        self._byte: bool = not base.is_never_zero

    def decode(self, b: bytes, s: int, e: int, levels: int) -> Any:
        base: Codec[T] = self._base
        if not self._byte:
            if base.size is None:
                return None if s == e else base.decode(b, s, e, levels)
            check_size(s, e, 2)
            return None if b[s] == 0 and b[s + 1] == 0 else base.decode(b, s, e, levels)
        if s == e:
            decode_error(Reason.TOO_SHORT, "expected a presence byte")
        presence: int = b[s]
        if presence == 1:
            value: T = base.decode(b, s + 1, e, levels)
            return Some(value) if base.is_optional else value
        if presence != 0:
            decode_error(Reason.INVALID_OPTIONAL)
        base.check_absent(b, s + 1, e)
        return None

    def encode(self, v: Any, out: bytearray, levels: int) -> None:
        base: Codec[T] = self._base
        if v is None:
            if self._byte:
                out.append(0)
            base.write_absent(out)
            return
        if self._byte:
            out.append(1)
        base.encode(v.value if base.is_optional else v, out, levels)

    def read(self, m: memoryview, s: int, e: int) -> Any:
        base: Codec[T] = self._base
        if not self._byte:
            if base.size is None:
                return None if s == e else base.read(m, s, e)
            return None if m[s] == 0 and m[s + 1] == 0 else base.read(m, s, e)
        if m[s] == 0:
            return None
        value: Any = base.read(m, s + 1, e)
        return Some(value) if base.is_optional else value

    def key(self, v: Any) -> Any:
        base: Codec[T] = self._base
        if v is None:
            return (False,)
        return (True, base.key(v.value if base.is_optional else v))

    def write_json(self, v: Any, out: list[str]) -> None:
        base: Codec[T] = self._base
        if base.is_optional:
            if v is None:
                out.append("[]")
            else:
                out.append("[")
                base.write_json(v.value, out)
                out.append("]")
        elif v is None:
            out.append("null")
        else:
            base.write_json(v, out)

    def read_json(self, j: Any, levels: int) -> Any:
        base: Codec[T] = self._base
        if base.is_optional:
            values: list[Any] = expect_list(j, "a nested optional value")
            if len(values) > 1:
                fail(f"expected zero or one values, got {len(values)}")
            return Some(base.read_json(values[0], levels)) if values else None
        return None if j is None else base.read_json(j, levels)


BITSET: Final = BitsetCodec()
BYTES: Final = BytesCodec()
