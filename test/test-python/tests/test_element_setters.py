"""The element setters of a `Buf` and a `Mut`, and the `ViewMut` that a `Mut` and a `Buf` both are."""

from __future__ import annotations

import dataclasses
import itertools
import unittest
import uuid
from collections import defaultdict
from typing import Any

import proto_packet as pp
from proto_packet import support as pps
from proto_packet._elements import encoded, remove_entry, set_entry

from proto_packet_test.messages.collections import Collections, CollectionsBuf, Entry
from proto_packet_test.structs import fields
from proto_packet_test.structs.arrays import (
    ArrayFields,
    ArrayFieldsBuf,
    ArrayFieldsMut,
    ArrayFieldsViewMut,
)
from proto_packet_test.structs.empty import Empty
from proto_packet_test.structs.lists import Tree, TreeBuf
from proto_packet_test.structs.maps import MapFields, MapFieldsBuf
from proto_packet_test.structs.nested import (
    Point,
    PointBuf,
    PointMut,
    PointViewMut,
    StructFields,
    StructFieldsBuf,
    StructFieldsMut,
    StructFieldsViewMut,
)
from proto_packet_test.structs.sets import SetFields, SetFieldsBuf
from proto_packet_test.structs.types import SpecialTypes
from tests.support import Vector, vectors

ID: uuid.UUID = uuid.UUID("00112233-4455-6677-8899-aabbccddeeff")


def arrays() -> ArrayFields:
    """Gets the `ArrayFields` the tests set the elements of."""
    return ArrayFields(
        (1.0, 2.0, 3.0),
        (True, False),
        (Point(1, 2), Point(3, 4)),
        (b"\x01\x02\x03", b"\x04\x05\x06"),
        None,
        ((1, 2), (3, 4)),
        ("a", "bc"),
        None,
    )


def maps() -> MapFields:
    """Gets a `MapFields` without entries, whose optional map is absent."""
    empty: pp.FrozenMap[Any, Any] = pp.FrozenMap()
    return MapFields(empty, empty, empty, empty, empty, None, empty)


def sets(eight: frozenset[bool] = frozenset()) -> SetFields:
    """Gets a `SetFields` without elements but the bits, whose optional set is absent."""
    empty: frozenset[Any] = frozenset()
    return SetFields(empty, empty, empty, empty, empty, None, empty, eight)


def tree(levels: int) -> Tree:
    """Gets a tree of the `levels`, each holding the next as its child."""
    value: Tree = Tree(0, ())
    for _ in range(1, levels):
        value = Tree(0, (value,))
    return value


def by_type() -> dict[str, list[Vector]]:
    """Gets the vectors of each struct and message."""
    groups: dict[str, list[Vector]] = defaultdict(list)
    for vector in vectors():
        if issubclass(vector.type(), pp.Struct | pp.Message):
            groups[vector.type_name].append(vector)
    return groups


def with_element(values: Any, index: int, value: Any) -> Any:
    """Gets the list or the array `values` with the `value` at the `index`."""
    if isinstance(values, bytes):
        return values[:index] + bytes((value,)) + values[index + 1 :]
    return (*values[:index], value, *values[index + 1 :])


def same(a: Any, b: Any) -> bool:
    """Checks if `a` and `b` are the same element of a set or key of a map, where a NaN is one."""
    return bool(a == b) or (a != a and b != b)


def without(elements: frozenset[Any], element: Any) -> frozenset[Any]:
    """Gets the `elements` without the `element`."""
    return frozenset(x for x in elements if not same(x, element))


def without_key(entries: Any, key: Any) -> list[tuple[Any, Any]]:
    """Gets the entries of the map `entries` without the `key`, or none for an absent map."""
    return [(k, v) for k, v in (entries or {}).items() if not same(k, key)]


class TestElementSetters(unittest.TestCase):
    """The element setters of a `Buf` and a `Mut`."""

    def test_vectors(self) -> None:
        """The `Buf` of a vector with an element of another vector of its type set is the encoding
        of the native value with that element, for each element setter."""
        counts: dict[str, int] = defaultdict(int)
        for name, group in by_type().items():
            for first, second in itertools.product(group, repeat=2):
                with self.subTest(name, first=first.json, second=second.json):
                    for source in [
                        pp.decode(second.type(), second.data),
                        second.form("Ref")(second.data),
                    ]:
                        self.check_vector(first, second, source, counts)
        for kind in ["list", "added", "removed", "entry set", "entry removed"]:
            self.assertGreater(counts[kind], 0, kind)

    def check_vector(
        self, vector: Vector, other: Vector, source: Any, counts: dict[str, int]
    ) -> None:
        """Sets the elements of each field of the `Buf` of the `vector` to the elements of the
        `source` form of the `other` vector."""
        cls: type[Any] = vector.type()
        native: Any = pp.decode(cls, vector.data)
        others: Any = pp.decode(cls, other.data)
        buf: Any = vector.form("Buf")(vector.data)
        for field in dataclasses.fields(native):
            name: str = field.name
            if hasattr(buf, f"set_{name}_at"):
                native = self.check_list(buf, native, others, source, name, counts)
            elif hasattr(buf, f"add_{name}_element"):
                native = self.check_set(buf, native, others, name, counts)
            elif hasattr(buf, f"set_{name}_entry"):
                native = self.check_map(buf, native, others, source, name, counts)
            self.assertEqual(buf.encode(), pp.encode(cls, native), name)
        vector.form("Buf")(buf.encode())

    def check_list(
        self,
        buf: Any,
        native: Any,
        others: Any,
        source: Any,
        name: str,
        counts: dict[str, int],
    ) -> Any:
        """Sets each element of the list or the array `name` to the one of `others` at its index.

        - An index past the last element fails and changes nothing.
        """
        values: Any = getattr(native, name)
        other_values: Any = getattr(others, name)
        elements: Any = getattr(source, name)
        setter: Any = getattr(buf, f"set_{name}_at")
        count: int = 0 if values is None else len(values)
        if values is not None and other_values:
            for index in range(count):
                at: int = index % len(other_values)
                setter(index, elements[at])
                values = with_element(values, index, other_values[at])
                native = dataclasses.replace(native, **{name: values})
                self.assertEqual(buf.encode(), native.encode(), f"{name}[{index}]")
                counts["list"] += 1
        samples: Any = other_values or values
        if samples:
            data: bytes = buf.encode()
            with self.assertRaises(IndexError):
                setter(count, samples[0])
            self.assertEqual(buf.encode(), data, name)
        return native

    def check_set(
        self, buf: Any, native: Any, others: Any, name: str, counts: dict[str, int]
    ) -> Any:
        """Adds each element of `others` to the set `name`, and then removes every element."""
        values: Any = getattr(native, name)
        for element in getattr(others, name) or ():
            elements: frozenset[Any] = values or frozenset()
            added: bool = getattr(buf, f"add_{name}_element")(element)
            self.assertEqual(added, not any(same(element, x) for x in elements), name)
            values = without(elements, element) | {element}
            native = dataclasses.replace(native, **{name: values})
            self.assertEqual(buf.encode(), native.encode(), name)
            counts["added"] += added
        remover: Any = getattr(buf, f"remove_{name}_element")
        for element in list(values or ()):
            self.assertTrue(remover(element), name)
            self.assertFalse(remover(element), name)
            values = without(values, element)
            native = dataclasses.replace(native, **{name: values})
            self.assertEqual(buf.encode(), native.encode(), name)
            counts["removed"] += 1
        return native

    def check_map(
        self,
        buf: Any,
        native: Any,
        others: Any,
        source: Any,
        name: str,
        counts: dict[str, int],
    ) -> Any:
        """Sets each entry of `others` in the map `name`, and then removes every key."""
        values: Any = getattr(native, name)
        entries: Any = (getattr(others, name) or pp.FrozenMap()).items()
        sources: Any = (getattr(source, name) or pp.FrozenMap()).values()
        for (key, value), buf_value in zip(entries, sources, strict=True):
            getattr(buf, f"set_{name}_entry")(key, buf_value)
            values = pp.FrozenMap([*without_key(values, key), (key, value)])
            native = dataclasses.replace(native, **{name: values})
            self.assertEqual(buf.encode(), native.encode(), name)
            counts["entry set"] += 1
        remover: Any = getattr(buf, f"remove_{name}_entry")
        for key in list(values or ()):
            self.assertTrue(remover(key), name)
            self.assertFalse(remover(key), name)
            values = pp.FrozenMap(without_key(values, key))
            native = dataclasses.replace(native, **{name: values})
            self.assertEqual(buf.encode(), native.encode(), name)
            counts["entry removed"] += 1
        return native

    def test_mut_vectors(self) -> None:
        """A `Mut` sets each element of an array of the header of a vector in place, to the
        element of another vector of its type."""
        count: int = 0
        for name, group in by_type().items():
            cls: type[Any] = group[0].type()
            if not issubclass(cls, pp.Struct):
                continue
            mut_cls: type[Any] = group[0].form("Mut")
            setters: list[str] = [
                member
                for member, value in vars(mut_cls).items()
                if member.startswith("set_") and not isinstance(value, property)
            ]
            for first, second in itertools.product(group, repeat=2):
                with self.subTest(name, first=first.json, second=second.json):
                    native: Any = pp.decode(cls, first.data)
                    others: Any = pp.decode(cls, second.data)
                    data: bytearray = bytearray(first.data)
                    mut: Any = mut_cls(data)
                    for setter in setters:
                        field: str = setter.removeprefix("set_").removesuffix("_at")
                        values: Any = getattr(native, field)
                        other_values: Any = getattr(others, field)
                        if values is None:
                            with self.assertRaises(IndexError):
                                getattr(mut, setter)(0, 0)
                            continue
                        if other_values is None:
                            continue
                        for index, value in enumerate(other_values):
                            getattr(mut, setter)(index, value)
                            values = with_element(values, index, value)
                            native = dataclasses.replace(native, **{field: values})
                            self.assertEqual(bytes(data), native.encode(), setter)
                            count += 1
        self.assertGreater(count, 0)

    def test_arrays(self) -> None:
        """An element of an array of the header is set in place, and one of the tail can have
        another size."""
        expected: ArrayFields = dataclasses.replace(
            arrays(),
            one=(1.0, 9.0, 3.0),
            two=(True, True),
            three=(Point(7, 7), Point(3, 4)),
            four=(b"\x01\x02\x03", bytes(3)),
        )
        data: bytearray = bytearray(arrays().encode())
        mut: ArrayFieldsMut = ArrayFieldsMut(data)
        mut.set_one_at(1, 9.0)
        mut.set_two_at(-1, True)
        mut.set_three_at(0, Point(7, 7))
        mut.set_four_at(1, bytes(3))
        with self.assertRaises(IndexError):
            mut.set_one_at(3, 0.0)
        with self.assertRaises(IndexError):
            mut.set_one_at(-4, 0.0)
        self.assertEqual(bytes(data), expected.encode())

        buf: ArrayFieldsBuf = ArrayFieldsBuf(arrays())
        buf.set_six_at(1, (9, 9))
        buf.set_seven_at(0, "long text")
        with self.assertRaises(IndexError):
            buf.set_six_at(2, (0, 0))
        with self.assertRaises(IndexError):
            buf.set_seven_at(2, "")
        changed: ArrayFields = dataclasses.replace(
            arrays(), six=((1, 2), (9, 9)), seven=("long text", "bc")
        )
        self.assertEqual(buf.encode(), changed.encode())
        ArrayFieldsBuf(buf.encode())

    def test_optional_arrays(self) -> None:
        """An absent array has no elements in any form, and a present one is set in each."""
        data: bytearray = bytearray(arrays().encode())
        with self.assertRaises(IndexError):
            ArrayFieldsMut(data).set_five_at(0, 1)
        buf: ArrayFieldsBuf = ArrayFieldsBuf(arrays())
        with self.assertRaises(IndexError):
            buf.set_five_at(0, 1)
        with self.assertRaises(IndexError):
            buf.set_eight_at(0, b"\x01")
        self.assertEqual(buf.encode(), arrays().encode())

        present: ArrayFields = dataclasses.replace(
            arrays(), five=(1, 2, 3, 4), eight=(b"\x01", b"\x02")
        )
        buf = ArrayFieldsBuf(present)
        buf.set_five_at(1, 9)
        buf.set_eight_at(0, b"\x07\x07")
        expected: ArrayFields = dataclasses.replace(
            present, five=(1, 9, 3, 4), eight=(b"\x07\x07", b"\x02")
        )
        self.assertEqual(buf.encode(), expected.encode())

    def test_rejected_elements(self) -> None:
        """An element out of the range of its type fails to be set, and changes nothing."""
        data: bytearray = bytearray(arrays().encode())
        mut: ArrayFieldsMut = ArrayFieldsMut(data)
        buf: ArrayFieldsBuf = ArrayFieldsBuf(arrays())
        test_cases: list[tuple[Any, pp.Reason]] = [
            (lambda: mut.set_four_at(0, b"\x01"), pp.Reason.INVALID_LENGTH),
            (lambda: buf.set_four_at(0, b"\x01"), pp.Reason.INVALID_LENGTH),
            (lambda: buf.set_six_at(0, (1, 2, 3)), pp.Reason.INVALID_LENGTH),
            (lambda: buf.set_six_at(0, (-1, 2)), pp.Reason.OUT_OF_RANGE),
        ]
        for index, (set_element, reason) in enumerate(test_cases):
            with self.subTest(index), self.assertRaises(pp.EncodeError) as context:
                set_element()
            self.assertEqual(context.exception.reason, reason)
        self.assertEqual(bytes(data), arrays().encode())
        self.assertEqual(buf.encode(), arrays().encode())

        byte_lists: fields.ListFields = fields.ListFields(b"abc", b"de", pp.FrozenMap())
        byte_buf: fields.ListFieldsBuf = fields.ListFieldsBuf(byte_lists)
        for set_byte in [byte_buf.set_one_at, byte_buf.set_two_at]:
            with self.assertRaises(pp.EncodeError) as context:
                set_byte(0, 256)
            self.assertEqual(context.exception.reason, pp.Reason.OUT_OF_RANGE)
        byte_buf.set_one_at(1, 0)
        byte_buf.set_two_at(1, 0)
        changed: fields.ListFields = fields.ListFields(b"a\0c", b"d\0", pp.FrozenMap())
        self.assertEqual(byte_buf.encode(), changed.encode())

    def test_maps(self) -> None:
        """A key is added in order, a key that is there gets the new value, and a removed key is
        gone."""
        native: MapFields = dataclasses.replace(
            maps(),
            one=pp.FrozenMap({1: 10, 3: 30}),
            two=pp.FrozenMap({"b": "x"}),
            seven=pp.FrozenMap({4: Empty()}),
        )
        buf: MapFieldsBuf = MapFieldsBuf(native)
        for key, value in [(2, 20), (3, 33), (0, 0), (9, 2**64 - 1)]:
            buf.set_one_entry(key, value)
        buf.set_two_entry("a", "y")
        special: SpecialTypes = SpecialTypes(ID, "v")
        buf.set_three_entry(Point(1, 2), special)
        buf.set_seven_entry(2, Empty())
        expected: MapFields = dataclasses.replace(
            native,
            one=pp.FrozenMap({0: 0, 1: 10, 2: 20, 3: 33, 9: 2**64 - 1}),
            two=pp.FrozenMap({"a": "y", "b": "x"}),
            three=pp.FrozenMap({Point(1, 2): special}),
            seven=pp.FrozenMap({2: Empty(), 4: Empty()}),
        )
        self.assertEqual(buf.encode(), expected.encode())

        self.assertTrue(buf.remove_one_entry(1))
        self.assertFalse(buf.remove_one_entry(5))
        self.assertFalse(buf.remove_one_entry(-1))
        for text in ["a", "b"]:
            self.assertTrue(buf.remove_two_entry(text), text)
        expected = dataclasses.replace(
            expected,
            one=pp.FrozenMap({0: 0, 2: 20, 3: 33, 9: 2**64 - 1}),
            two=pp.FrozenMap(),
        )
        self.assertEqual(buf.encode(), expected.encode())
        MapFieldsBuf(buf.encode())

    def test_absent_maps_and_sets(self) -> None:
        """An absent map or set gets its first element, and nothing is ever removed from it."""
        buf: MapFieldsBuf = MapFieldsBuf(maps())
        value: tuple[float, float] = (1.0, 2.0)
        self.assertFalse(buf.remove_six_entry(ID))
        self.assertEqual(buf.encode(), maps().encode())
        buf.set_six_entry(ID, value)
        expected: MapFields = dataclasses.replace(maps(), six=pp.FrozenMap({ID: value}))
        self.assertEqual(buf.encode(), expected.encode())

        set_buf: SetFieldsBuf = SetFieldsBuf(sets())
        self.assertFalse(set_buf.remove_six_element(ID))
        self.assertTrue(set_buf.add_six_element(ID))
        self.assertFalse(set_buf.add_six_element(ID))
        expected_sets: SetFields = dataclasses.replace(sets(), six=frozenset({ID}))
        self.assertEqual(set_buf.decode(), expected_sets)

    def test_sets(self) -> None:
        """A set keeps the order of its elements when one is added or removed."""
        native: SetFields = SetFields(
            frozenset({1, 7}),
            frozenset({"a"}),
            frozenset(),
            frozenset(),
            frozenset(),
            None,
            frozenset({Empty()}),
            frozenset({False}),
        )
        buf: SetFieldsBuf = SetFieldsBuf(native)
        self.assertTrue(buf.add_two_element("c"))
        self.assertTrue(buf.add_two_element("b"))
        self.assertFalse(buf.add_two_element("b"))
        self.assertTrue(buf.remove_one_element(7))
        self.assertFalse(buf.remove_one_element(7))
        wrong: Any = "7"
        self.assertFalse(buf.remove_one_element(wrong))
        self.assertTrue(buf.add_five_element(frozenset({2})))
        self.assertTrue(buf.remove_seven_element(Empty()))
        self.assertTrue(buf.add_eight_element(True))
        expected: SetFields = dataclasses.replace(
            native,
            one=frozenset({1}),
            two=frozenset({"a", "b", "c"}),
            five=frozenset({frozenset({2})}),
            seven=frozenset(),
            eight=frozenset({False, True}),
        )
        self.assertEqual(buf.encode(), expected.encode())
        SetFieldsBuf(buf.encode())

    def test_bits(self) -> None:
        """A bit is added to and removed from each index of the values of a map and of a set."""
        # no map of the test schema has bits as its values
        codec: pps.MapCodec[int, bool] = pps.MapCodec(pps.U8, pps.BOOL)
        for count in range(18):
            entries: dict[int, bool] = {2 * i + 1: i % 3 == 0 for i in range(count)}
            data: bytes = bytes(encoded(codec, pp.FrozenMap(entries)))
            for key, value in itertools.product(range(2 * count + 1), [False, True]):
                added: bytearray = bytearray(data)
                changed: bytes | None = set_entry(codec, memoryview(added), key, value)
                native: dict[int, bool] = {**entries, key: value}
                self.assertEqual(
                    added if changed is None else changed,
                    encoded(codec, pp.FrozenMap(native)),
                    f"{count} {key} {value}",
                )
            for key in range(2 * count + 1):
                left: dict[int, bool] = {k: v for k, v in entries.items() if k != key}
                changed = remove_entry(codec, memoryview(bytearray(data)), key)
                self.assertEqual(changed is not None, key in entries)
                self.assertEqual(
                    data if changed is None else changed,
                    encoded(codec, pp.FrozenMap(left)),
                    f"{count} {key}",
                )

        elements: list[bool] = [False, True]
        subsets: list[frozenset[bool]] = [
            frozenset(subset)
            for count in range(3)
            for subset in itertools.combinations(elements, count)
        ]
        for subset, element in itertools.product(subsets, elements):
            buf: SetFieldsBuf = SetFieldsBuf(sets(subset))
            self.assertEqual(buf.add_eight_element(element), element not in subset)
            self.assertEqual(buf.encode(), sets(subset | {element}).encode())
            buf = SetFieldsBuf(sets(subset))
            self.assertEqual(buf.remove_eight_element(element), element in subset)
            self.assertEqual(buf.encode(), sets(subset - {element}).encode())

    def test_messages(self) -> None:
        """An absent field of a message has no elements, and an absent map gets its first entry."""
        buf: CollectionsBuf = CollectionsBuf(Collections())
        with self.assertRaises(IndexError):
            buf.set_one_at(0, 1)
        with self.assertRaises(IndexError):
            buf.set_four_at(0, 1)
        buf.set_seven_entry("k", 5)

        buf.one = (1, 2, 3)
        buf.set_one_at(2, 9)
        buf.two = ("a", "b")
        buf.set_two_at(0, "long")
        buf.three = (Entry(),)
        entry: Entry = Entry(key="e", value=4)
        buf.set_three_at(0, entry)
        buf.four = (1, 2, 3)
        buf.set_four_at(1, 7)
        buf.five = (False,) * 10
        buf.set_five_at(9, True)
        expected: Collections = Collections(
            one=(1, 2, 9),
            two=("long", "b"),
            three=(entry,),
            four=(1, 7, 3),
            five=(False,) * 9 + (True,),
            seven=pp.FrozenMap({"k": 5}),
        )
        self.assertEqual(buf, expected)
        self.assertEqual(buf.encode(), expected.encode())

        # removing the last entry leaves an empty map
        self.assertTrue(buf.remove_seven_entry("k"))
        self.assertEqual(
            buf.decode(), dataclasses.replace(expected, seven=pp.FrozenMap())
        )
        CollectionsBuf(buf.encode())

    def test_levels(self) -> None:
        """An element that is set in a list is a level below the first, like its field."""
        buf: TreeBuf = TreeBuf(tree(2))
        buf.set_children_at(0, tree(pp.MAX_NESTED_LEVELS - 1))
        self.assertEqual(buf.encode(), tree(pp.MAX_NESTED_LEVELS).encode())
        with self.assertRaises(pp.EncodeError) as context:
            buf.set_children_at(0, tree(pp.MAX_NESTED_LEVELS))
        self.assertEqual(context.exception.reason, pp.Reason.NESTED_TOO_DEEP)
        self.assertEqual(buf.encode(), tree(pp.MAX_NESTED_LEVELS).encode())


def set_point(view: PointViewMut) -> None:
    """Sets the fields of the `view` of a `Point`."""
    view.x = 7
    view.y = 8


def set_fields(view: StructFieldsViewMut) -> None:
    """Sets the fields in the header of the `view` of a `StructFields`."""
    view.one = Point(5, 6)
    view.two = PointMut(bytearray(Point(7, 8).encode()))


def set_arrays(view: ArrayFieldsViewMut) -> None:
    """Sets the fields and the elements of the arrays in the header of the `view`."""
    view.set_one_at(1, 9.0)
    view.set_two_at(1, True)
    view.set_three_at(0, Point(7, 7))
    view.set_four_at(1, bytes(3))
    view.two = (False, False)


class TestViewMuts(unittest.TestCase):
    """The `ViewMut` of a struct, which its `Mut` and its `Buf` both are."""

    def test_points(self) -> None:
        """A `Mut` and a `Buf` set the fields of a `Point` through its `ViewMut`."""
        data: bytearray = bytearray(Point(1, 2).encode())
        buf: PointBuf = PointBuf(Point(1, 2))
        for view in [PointMut(data), buf]:
            set_point(view)
        self.assertEqual(bytes(data), Point(7, 8).encode())
        self.assertEqual(buf, Point(7, 8))

    def test_struct_fields(self) -> None:
        """A `ViewMut` sets the struct fields of the header, from any of their forms."""
        native: StructFields = StructFields(
            Point(1, 2), None, SpecialTypes(ID, "ab"), None
        )
        data: bytearray = bytearray(native.encode())
        buf: StructFieldsBuf = StructFieldsBuf(native)
        for view in [StructFieldsMut(data), buf]:
            set_fields(view)
        expected: StructFields = dataclasses.replace(
            native, one=Point(5, 6), two=Point(7, 8)
        )
        self.assertEqual(bytes(data), expected.encode())
        self.assertEqual(buf.decode(), expected)

    def test_arrays(self) -> None:
        """A `ViewMut` sets an element of an array of the header in place."""
        data: bytearray = bytearray(arrays().encode())
        buf: ArrayFieldsBuf = ArrayFieldsBuf(arrays())
        for view in [ArrayFieldsMut(data), buf]:
            set_arrays(view)
            with self.assertRaises(IndexError):
                view.set_two_at(2, True)
        expected: ArrayFields = dataclasses.replace(
            arrays(),
            one=(1.0, 9.0, 3.0),
            two=(False, False),
            three=(Point(7, 7), Point(3, 4)),
            four=(b"\x01\x02\x03", bytes(3)),
        )
        self.assertEqual(bytes(data), expected.encode())
        self.assertEqual(buf.encode(), expected.encode())
