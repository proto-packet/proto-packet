"""The views of encoded lists, arrays, sets and maps, and the mapped pieces of a builder."""

from __future__ import annotations

import operator
import struct
from collections.abc import (
    Callable,
    Collection,
    ItemsView,
    Iterable,
    Iterator,
    Mapping,
    Sequence,
)
from collections.abc import Set as AbstractSet
from typing import TYPE_CHECKING, Any, Final, overload

if TYPE_CHECKING:
    from proto_packet._codec import Codec

_U32: Final = struct.Struct("<I")

_READ_LEVELS: Final = 64
"""The levels to decode an element of valid bytes with, which can't run out."""

type ListView[T] = Sequence[T]
"""A list or an array in a `View`: a tuple, a `ListRef` or any other sequence."""

type SetView[T] = AbstractSet[T]
"""A set in a `View`: a frozen set, a `SetRef` or any other set."""

type MapView[K, V] = Mapping[K, V]
"""A map in a `View`: a frozen map, a `MapRef` or any other map."""


class ListRef[T](Sequence[T]):
    """The elements of an encoded list or array, read in place when they are used.

    - An element is in the form of a `Ref`: a nested struct is its `Ref`, and bytes a `memoryview`.
    - It equals any sequence of equal elements.
    """

    __slots__ = ("_count", "_elem", "_m", "_size", "_t")

    def __init__(
        self, elem: Codec[Any], m: memoryview, count: int, size: int | None, t: int
    ) -> None:
        """Creates the view of the `count` elements of the `elem` codec in the valid bytes `m`.

        - The elements are back to back when they have a `size`.
        - Else they are entries, and their end list is at `t`.
        """
        self._elem: Codec[Any] = elem
        self._m: memoryview = m
        self._count: int = count
        self._size: int | None = size
        self._t: int = t

    def _bounds(self, index: int) -> tuple[int, int]:
        """Gets the start and the end of the element with the `index`."""
        size: int | None = self._size
        if size is not None:
            return index * size, index * size + size
        m: memoryview = self._m
        t: int = self._t
        last: int = self._count - 1
        s: int = (
            t + 4 * last
            if index == 0
            else t + _U32.unpack_from(m, t + 4 * index - 4)[0]
        )
        e: int = len(m) if index == last else t + _U32.unpack_from(m, t + 4 * index)[0]
        return s, e

    def _index(self, index: int) -> int:
        """Gets the `index` from the start, which can be from the end when it is negative."""
        count: int = self._count
        if index < 0:
            index += count
        if not 0 <= index < count:
            raise IndexError("list index out of range")
        return index

    def _native(self, index: int) -> Any:
        """Decodes the element with the `index`, which isn't negative."""
        s, e = self._bounds(index)
        return self._elem.decode(self._m[s:e].tobytes(), 0, e - s, _READ_LEVELS)

    def __len__(self) -> int:
        return self._count

    @overload
    def __getitem__(self, index: int) -> T: ...

    @overload
    def __getitem__(self, index: slice) -> tuple[T, ...]: ...

    def __getitem__(self, index: int | slice) -> T | tuple[T, ...]:
        if isinstance(index, slice):
            return tuple(self[i] for i in range(*index.indices(self._count)))
        s, e = self._bounds(self._index(index))
        value: T = self._elem.read(self._m, s, e)
        return value

    def __iter__(self) -> Iterator[T]:
        elem: Codec[Any] = self._elem
        m: memoryview = self._m
        for index in range(self._count):
            s, e = self._bounds(index)
            yield elem.read(m, s, e)

    def __eq__(self, other: object) -> bool:
        if not isinstance(other, Sequence) or isinstance(other, str | bytes):
            return NotImplemented
        return len(self) == len(other) and all(map(operator.eq, self, other))

    def __repr__(self) -> str:
        return f"ListRef({list(self)!r})"


class BitsRef(Sequence[bool]):
    """The bits of an encoded bitset, `[]bool` or `[N]bool`, read in place when they are used.

    - It equals any sequence of equal bits.
    """

    __slots__ = ("_count", "_m")

    def __init__(self, m: memoryview, count: int) -> None:
        """Creates the view of the `count` bits of the valid bytes `m`."""
        self._m: memoryview = m
        self._count: int = count

    def _native(self, index: int) -> Any:
        """Gets the bit with the `index`, which isn't negative."""
        return self._m[index >> 3] >> (index & 7) & 1 == 1

    def __len__(self) -> int:
        return self._count

    @overload
    def __getitem__(self, index: int) -> bool: ...

    @overload
    def __getitem__(self, index: slice) -> tuple[bool, ...]: ...

    def __getitem__(self, index: int | slice) -> bool | tuple[bool, ...]:
        if isinstance(index, slice):
            return tuple(map(self._native, range(*index.indices(self._count))))
        count: int = self._count
        if index < 0:
            index += count
        if not 0 <= index < count:
            raise IndexError("list index out of range")
        bit: bool = self._native(index)
        return bit

    def __iter__(self) -> Iterator[bool]:
        return map(self._native, range(self._count))

    def __eq__(self, other: object) -> bool:
        if not isinstance(other, Sequence) or isinstance(other, str | bytes):
            return NotImplemented
        return len(self) == len(other) and all(map(operator.eq, self, other))

    def __repr__(self) -> str:
        return f"BitsRef({list(self)!r})"


def place(
    elem: Codec[Any], items: ListRef[Any] | BitsRef, key: Any
) -> tuple[int, bool]:
    """Gets the index of the element with the `key` in the sorted `items`, and if there is one.

    - Without one, it is the index of the first element after the key.
    """
    low: int = 0
    high: int = len(items)
    while low < high:
        mid: int = (low + high) // 2
        other: Any = elem.key(items._native(mid))
        if other < key:
            low = mid + 1
        elif key < other:
            high = mid
        else:
            return mid, True
    return low, False


def search(elem: Codec[Any], items: ListRef[Any] | BitsRef, x: object) -> int:
    """Gets the index of `x` in the sorted `items` of the `elem` codec, or -1 if it isn't one.

    - An `x` that isn't a value of the type is in no place.
    """
    value: Any = x
    try:
        index, is_in = place(elem, items, elem.key(value))
    except (TypeError, AttributeError, ValueError):
        return -1
    return index if is_in else -1


class SetRef[T](AbstractSet[T]):
    """The elements of an encoded set, decoded when they are used.

    - A lookup searches the elements in their order, so it decodes only a few of them.
    """

    __slots__ = ("_elem", "_items")

    def __init__(self, elem: Codec[Any], items: ListRef[Any] | BitsRef) -> None:
        """Creates the view of the set of the `elem` codec, whose elements are the `items`."""
        self._elem: Codec[Any] = elem
        self._items: ListRef[Any] | BitsRef = items

    @classmethod
    def _from_iterable(cls, it: Iterable[Any]) -> frozenset[Any]:
        return frozenset(it)

    def __contains__(self, x: object) -> bool:
        return search(self._elem, self._items, x) >= 0

    def __iter__(self) -> Iterator[T]:
        return map(self._items._native, range(len(self._items)))

    def __len__(self) -> int:
        return len(self._items)

    def __repr__(self) -> str:
        return f"SetRef({list(self)!r})"


class MapRef[K, V](Mapping[K, V]):
    """The entries of an encoded map: its keys are decoded, and its values are read in place.

    - A lookup searches the keys in their order, so it decodes only a few of them.
    - A value is in the form of a `Ref`, like an element of a `ListRef`.
    """

    __slots__ = ("_key", "_keys", "_values")

    def __init__(
        self,
        key: Codec[Any],
        keys: ListRef[Any] | BitsRef,
        values: ListRef[Any] | BitsRef,
    ) -> None:
        """Creates the view of the map of the `key` codec, with its `keys` and its `values`."""
        self._key: Codec[Any] = key
        self._keys: ListRef[Any] | BitsRef = keys
        self._values: ListRef[Any] | BitsRef = values

    def __getitem__(self, key: K) -> V:
        index: int = search(self._key, self._keys, key)
        if index < 0:
            raise KeyError(key)
        values: Any = self._values
        value: V = values[index]
        return value

    def __contains__(self, key: object) -> bool:
        return search(self._key, self._keys, key) >= 0

    def __iter__(self) -> Iterator[K]:
        return map(self._keys._native, range(len(self._keys)))

    def __len__(self) -> int:
        return len(self._keys)

    def __repr__(self) -> str:
        return f"MapRef({dict(self)!r})"


class MappedList[S, T](Sequence[T]):
    """A list whose elements are mapped from the `items` when they are used.

    - So a list of other values encodes without a tuple of its elements.
    """

    __slots__ = ("_f", "_items")

    def __init__(self, items: Sequence[S], f: Callable[[S], T]) -> None:
        self._items: Sequence[S] = items
        self._f: Callable[[S], T] = f

    def __len__(self) -> int:
        return len(self._items)

    @overload
    def __getitem__(self, index: int) -> T: ...

    @overload
    def __getitem__(self, index: slice) -> tuple[T, ...]: ...

    def __getitem__(self, index: int | slice) -> T | tuple[T, ...]:
        if isinstance(index, slice):
            return tuple(map(self._f, self._items[index]))
        return self._f(self._items[index])

    def __iter__(self) -> Iterator[T]:
        return map(self._f, self._items)


class MappedSet[S, T](AbstractSet[T]):
    """A set whose elements are mapped from the `items` when they are used.

    - No two items can map to the same element, so a set of other values encodes as it is.
    """

    __slots__ = ("_f", "_items")

    def __init__(self, items: Collection[S], f: Callable[[S], T]) -> None:
        self._items: Collection[S] = items
        self._f: Callable[[S], T] = f

    @classmethod
    def _from_iterable(cls, it: Iterable[Any]) -> frozenset[Any]:
        return frozenset(it)

    def __contains__(self, x: object) -> bool:
        return any(element == x for element in self)

    def __iter__(self) -> Iterator[T]:
        return map(self._f, self._items)

    def __len__(self) -> int:
        return len(self._items)


class MappedMap[S, K, V](Mapping[K, V]):
    """A map whose entries are mapped from the `items` when they are used.

    - No two items can map to the same key, so a map of other values encodes as it is.
    - A lookup maps every item once, the first time.
    """

    __slots__ = ("_f", "_found", "_items")

    def __init__(self, items: Collection[S], f: Callable[[S], tuple[K, V]]) -> None:
        self._items: Collection[S] = items
        self._f: Callable[[S], tuple[K, V]] = f
        self._found: dict[K, V] | None = None

    def items(self) -> ItemsView[K, V]:
        return _MappedItems(self)

    def __getitem__(self, key: K) -> V:
        if self._found is None:
            self._found = dict(map(self._f, self._items))
        return self._found[key]

    def __iter__(self) -> Iterator[K]:
        for key, _ in map(self._f, self._items):
            yield key

    def __len__(self) -> int:
        return len(self._items)

    def entries(self) -> Iterator[tuple[K, V]]:
        """Maps each item to its entry."""
        return map(self._f, self._items)


class _MappedItems[K, V](ItemsView[K, V]):
    """The entries of a mapped map, which maps each item once."""

    __slots__ = ()

    _mapping: MappedMap[Any, K, V]

    def __init__(self, mapping: MappedMap[Any, K, V]) -> None:
        super().__init__(mapping)

    def __iter__(self) -> Iterator[tuple[K, V]]:
        return self._mapping.entries()


def array_view(elem: Codec[Any], m: memoryview, count: int) -> ListRef[Any] | BitsRef:
    """Gets the view of the `count` elements of an array, or of the values of a map, in `m`."""
    if elem.is_bit:
        return BitsRef(m, count)
    return ListRef(elem, m, count, elem.size, 0)


def bits_count(m: memoryview) -> int:
    """Gets the number of bits of the valid bitset `m`, before its last 1 bit."""
    return 8 * len(m) + m[-1].bit_length() - 9 if m else 0
