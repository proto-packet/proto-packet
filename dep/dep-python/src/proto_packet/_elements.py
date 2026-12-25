"""The changes of an element of an encoded list, array, set or map, in the bytes of its field.

- The bytes of the other elements are kept as they are, and only the ones that a search looks at are
  decoded.
- An element of the same size is set in place, and any other change gets the new bytes of the field.
"""

from __future__ import annotations

import struct
from collections.abc import Buffer
from typing import Any, Final

from proto_packet._codec import MAX_LEN, MAX_NESTED_LEVELS, U8, Codec, encode_error
from proto_packet._collections import (
    ArrayCodec,
    BytesCodec,
    FixedBytesCodec,
    ListCodec,
    MapCodec,
    SetCodec,
    bits_bytes,
)
from proto_packet._errors import EncodeError, Reason
from proto_packet._views import BitsRef, ListRef, array_view, place, search

_U32: Final = struct.Struct("<I")


def encoded(codec: Codec[Any], value: Any) -> bytearray:
    """Encodes the `value` of a field, a case or an element, which is a level below its struct."""
    out: bytearray = bytearray()
    try:
        codec.encode(value, out, MAX_NESTED_LEVELS - 1)
    except (struct.error, OverflowError) as error:
        raise EncodeError(Reason.OUT_OF_RANGE, str(error)) from None
    return out


def set_bit(m: memoryview, bit: int, value: bool) -> None:
    """Sets the `bit` of `m` to the `value`."""
    mask: int = 1 << (bit & 7)
    m[bit >> 3] = m[bit >> 3] | mask if value else m[bit >> 3] & ~mask


def _index(index: int, count: int) -> int:
    """Gets the `index` of one of the `count` elements, which is from the end when it is negative.

    - Raises `IndexError` if there is no element at the `index`.
    """
    if index < 0:
        index += count
    if not 0 <= index < count:
        raise IndexError("list index out of range")
    return index


def _shifted(ends: bytes, delta: int) -> bytes:
    """Adds the `delta` to each of the `ends`.

    - They are added as one number, since no end is below 0 or above `u32::MAX` after it.
    """
    if delta == 0 or not ends:
        return ends
    ones: int = int.from_bytes(b"\1\0\0\0" * (len(ends) // 4), "little")
    shifted: int = int.from_bytes(ends, "little") + delta * ones
    return shifted.to_bytes(len(ends), "little")


class _Items:
    """The encoded elements of a list or an array, or the encoded keys or values of a map.

    - The elements of a list are after their count, or before a 1 bit when they are bits.
    - The elements of an array and the values of a map have neither.
    """

    __slots__ = ("_elem", "_is_list", "_m", "_view")

    def __init__(
        self,
        elem: Codec[Any],
        m: memoryview,
        view: ListRef[Any] | BitsRef,
        *,
        is_list: bool,
    ) -> None:
        """Creates the items of the `elem` codec in the valid bytes `m`, which the `view` reads."""
        self._elem: Codec[Any] = elem
        self._m: memoryview = m
        self._view: ListRef[Any] | BitsRef = view
        self._is_list: bool = is_list

    def __len__(self) -> int:
        return len(self._view)

    def encoded(self, value: Any) -> bytes:
        """Encodes the `value` of an element, which is the byte of a bit for a `bool`."""
        if self._elem.is_bit:
            return bits_bytes((value, *(False,) * 7))
        return bytes(encoded(self._elem, value))

    def search(self, value: Any) -> int:
        """Gets the index of the `value` in the sorted elements, or -1 if it isn't one."""
        return search(self._elem, self._view, value)

    def place(self, data: bytes) -> tuple[int, bool]:
        """Gets the index of the encoded element `data` in the sorted elements, and if it is one.

        - The index of any other element is the one it is added at.
        """
        elem: Codec[Any] = self._elem
        value: Any = elem.decode(data, 0, len(data), MAX_NESTED_LEVELS)
        return place(elem, self._view, elem.key(value))

    def set(self, at: int, data: bytes) -> bytes | None:
        """Sets the element at the index `at` to the encoded `data`.

        - Returns the new bytes of the elements, or `None` if they are changed in place.
        """
        view: ListRef[Any] | BitsRef = self._view
        if isinstance(view, BitsRef):
            set_bit(self._m, at, data[0] == 1)
            return None
        s, e = view._bounds(at)
        if e - s != len(data):
            return self._spliced(at, 1, data)
        self._m[s:e] = data
        return None

    def added(self, at: int, data: bytes) -> bytes:
        """Gets the bytes of the elements with the encoded `data` added at the index `at`."""
        return self._spliced(at, 0, data)

    def removed(self, at: int) -> bytes:
        """Gets the bytes of the elements without the one at the index `at`."""
        return self._spliced(at, 1, None)

    def _spliced(self, at: int, removed: int, data: bytes | None) -> bytes:
        """Gets the bytes of the elements without the `removed` count of elements at the index `at`,
        and with the encoded `data` there."""
        view: ListRef[Any] | BitsRef = self._view
        count: int = len(view) - removed + (data is not None)
        if count == 0:
            return b""
        if isinstance(view, BitsRef):
            return self._spliced_bits(at, removed, data, count)
        size: int | None = view._size
        if size is None and len(view):
            return self._spliced_entries(at, removed, data, count)
        if size is None and self._is_list:
            return _U32.pack(count) + (data or b"")
        s: int = at * (size or 0)
        e: int = s + removed * (size or 0)
        return b"".join((self._m[:s], data or b"", self._m[e:]))

    def _spliced_bits(
        self, at: int, removed: int, data: bytes | None, count: int
    ) -> bytes:
        """Gets the bytes of the `count` bits that `_spliced` leaves."""
        bits: int = int.from_bytes(self._m, "little")
        if not len(self) and self._is_list:
            bits = 1
        low: int = bits & ((1 << at) - 1)
        high: int = bits >> (at + removed)
        if data is not None:
            high = high << 1 | data[0]
        return (low | high << at).to_bytes((count + 7 + self._is_list) // 8, "little")

    def _spliced_entries(
        self, at: int, removed: int, data: bytes | None, count: int
    ) -> bytes:
        """Gets the bytes of the `count` entries that `_spliced` leaves.

        - The end list has the end of each entry but the last, from its own start.
        """
        m: memoryview = self._m
        t: int = 4 if self._is_list else 0
        entries: int = t + 4 * len(self) - 4
        ends: bytes = m[t:entries].tobytes() + _U32.pack(len(m) - t)
        s: int = entries if at == 0 else t + _U32.unpack_from(ends, 4 * at - 4)[0]
        e: int = t + _U32.unpack_from(ends, 4 * at)[0] if removed else s

        # the end list grows or shrinks by an end, which moves every entry
        table: int = 4 * (count - len(self))
        size: int = len(data or b"")
        if len(m) + table + size - (e - s) > MAX_LEN:
            encode_error(Reason.TOO_LARGE)
        out: bytearray = bytearray(_U32.pack(count) if self._is_list else b"")
        out += _shifted(ends[: 4 * at], table)
        if data is not None:
            out += _U32.pack(s - t + table + size)
        out += _shifted(ends[4 * (at + removed) :], table + size - (e - s))
        del out[-4:]
        out += m[entries:s]
        out += data or b""
        out += m[e:]
        return bytes(out)


def _map_items(codec: Codec[Any], m: memoryview) -> tuple[_Items, _Items]:
    """Gets the keys and the values of the encoded map `m`."""
    if not isinstance(codec, MapCodec):
        raise TypeError("not the codec of a map")
    keys_end: int = _U32.unpack_from(m, 0)[0] if m else 0
    keys: memoryview = m[4:keys_end]
    values: memoryview = m[keys_end:]
    view: ListRef[Any] | BitsRef = codec._keys.read(keys, 0, len(keys))
    return (
        _Items(codec._key, keys, view, is_list=True),
        _Items(
            codec._value,
            values,
            array_view(codec._value, values, len(view)),
            is_list=False,
        ),
    )


def _map_bytes(keys: Buffer, values: Buffer) -> bytes:
    """Gets the bytes of the map with the encoded `keys` and `values`, which aren't empty."""
    keys_end: int = 4 + memoryview(keys).nbytes
    if keys_end > MAX_LEN:
        encode_error(Reason.TOO_LARGE)
    return b"".join((_U32.pack(keys_end), keys, values))


def _set_items(codec: Codec[Any], m: memoryview) -> _Items:
    """Gets the elements of the encoded set `m`."""
    if not isinstance(codec, SetCodec):
        raise TypeError("not the codec of a set")
    return _Items(codec._elem, m, codec._list.read(m, 0, len(m)), is_list=True)


def set_element(codec: Codec[Any], m: memoryview, at: int, value: Any) -> bytes | None:
    """Sets the element at the index `at` of the encoded list or array `m` to the `value`.

    - Returns the new bytes of the field, or `None` if they are changed in place.
    - Raises `IndexError` if there is no element at the index `at`.
    - Raises `EncodeError` if the value is out of the range of its type.
    """
    if isinstance(codec, BytesCodec | FixedBytesCodec):
        m[_index(at, len(m))] = U8.check(value)
        return None
    if not isinstance(codec, ListCodec | ArrayCodec):
        raise TypeError("not the codec of a list or an array")
    items: _Items = _Items(
        codec._elem,
        m,
        codec.read(m, 0, len(m)),
        is_list=isinstance(codec, ListCodec),
    )
    at = _index(at, len(items))
    return items.set(at, items.encoded(value))


def add_element(codec: Codec[Any], m: memoryview, value: Any) -> bytes | None:
    """Adds the `value` to the encoded set `m`.

    - Returns the new bytes of the field, or `None` if the value was in the set.
    - Raises `EncodeError` if the value is out of the range of its type.
    """
    items: _Items = _set_items(codec, m)
    data: bytes = items.encoded(value)
    at, is_in = items.place(data)
    return None if is_in else items.added(at, data)


def remove_element(codec: Codec[Any], m: memoryview, value: Any) -> bytes | None:
    """Removes the `value` from the encoded set `m`.

    - Returns the new bytes of the field, or `None` if the value wasn't in the set.
    """
    items: _Items = _set_items(codec, m)
    at: int = items.search(value)
    return None if at < 0 else items.removed(at)


def set_entry(codec: Codec[Any], m: memoryview, key: Any, value: Any) -> bytes | None:
    """Sets the `value` of the `key` of the encoded map `m`.

    - Returns the new bytes of the field, or `None` if they are changed in place.
    - Raises `EncodeError` if the key or the value is out of the range of its type.
    """
    keys, values = _map_items(codec, m)
    key_data: bytes = keys.encoded(key)
    value_data: bytes = values.encoded(value)
    at, is_in = keys.place(key_data)
    if not is_in:
        return _map_bytes(keys.added(at, key_data), values.added(at, value_data))
    changed: bytes | None = values.set(at, value_data)
    return None if changed is None else _map_bytes(keys._m, changed)


def remove_entry(codec: Codec[Any], m: memoryview, key: Any) -> bytes | None:
    """Removes the `key` from the encoded map `m`.

    - Returns the new bytes of the field, or `None` if the key wasn't in the map.
    """
    keys, values = _map_items(codec, m)
    at: int = keys.search(key)
    if at < 0:
        return None
    if len(keys) == 1:
        return b""
    return _map_bytes(keys.removed(at), values.removed(at))
