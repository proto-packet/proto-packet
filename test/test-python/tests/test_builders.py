"""The builders: values with the fields of a type, whose lists, sets and maps are mapped when they
are encoded."""

from __future__ import annotations

import importlib
import types
import unittest
import uuid
from typing import Any

import proto_packet as pp

from proto_packet_test import boxing
from proto_packet_test.messages import optional_fields
from proto_packet_test.messages.collections import Collections, Entry
from proto_packet_test.structs import lists
from proto_packet_test.structs.empty import Empty
from proto_packet_test.structs.nested import Point, PointRef
from proto_packet_test.structs.types import SpecialTypes
from proto_packet_test.variants import cases, shapes
from tests.forms import message_builder

ID: uuid.UUID = uuid.UUID("00112233-4455-6677-8899-aabbccddeeff")


def loose(value: object) -> Any:
    """Gets the `value`, for a field of a native value, whose type is that of a decoded value."""
    return value


def tree_builder(tree: lists.Tree) -> Any:
    """Gets a builder of the `tree`, whose children are mapped by this fn."""
    return types.SimpleNamespace(
        value=tree.value, children=pp.MappedList(tree.children, tree_builder)
    )


class TestBuilders(unittest.TestCase):
    """The builders."""

    def check_builder(self, cls: type[Any], value: Any, native: Any) -> None:
        """Checks the builder `value` encodes like the `native` value, and so does its `Buf`."""
        data: bytes = pp.encode(cls, native)
        self.assertEqual(pp.encode(cls, value), data)
        module: Any = importlib.import_module(cls.__module__)
        buf_cls: type[Any] = getattr(module, cls.__name__ + "Buf")
        self.assertEqual(buf_cls(value).encode(), data)

    def test_mapped_lists(self) -> None:
        """The elements of the program are mapped to their values when the list is written."""
        numbers: list[int] = [1, 2, 255]
        keys: list[str] = ["a", "", "long text"]
        items: list[tuple[str, int]] = [("k", 1), ("", 2**32 - 1)]
        value: Any = message_builder(
            Collections,
            one=pp.MappedList(numbers, int),
            two=pp.MappedList(keys, str),
            three=pp.MappedList(
                items, lambda item: message_builder(Entry, key=item[0], value=item[1])
            ),
        )
        native: Collections = Collections(
            one=(1, 2, 255),
            two=tuple(keys),
            three=(Entry(key="k", value=1), Entry(key="", value=2**32 - 1)),
        )
        self.check_builder(Collections, value, native)

        # a mapped list without elements is still present
        empty: Any = message_builder(
            Collections,
            one=pp.MappedList([], int),
            two=pp.MappedList([], str),
            three=pp.MappedList([], int),
        )
        self.check_builder(Collections, empty, Collections(one=(), two=(), three=()))

        # each kind of element, and a list of lists that maps each element to a list
        fields: lists.ListFields = lists.ListFields(
            (1, 2, 2**32 - 1),
            (True, False),
            ("a", "", "long text"),
            (Point(1, 2), Point(3, 4)),
            (SpecialTypes(ID, "x"), SpecialTypes(uuid.UUID(int=0), "")),
            (b"\x01\x02", b"", b"\x09" * 5),
            (5,),
            (Empty(), Empty()),
        )
        lists_builder: Any = types.SimpleNamespace(
            one=pp.MappedList(fields.one, int),
            two=pp.MappedList(fields.two, bool),
            three=pp.MappedList(fields.three, str),
            four=pp.MappedList(fields.four, lambda point: PointRef(point.encode())),
            five=pp.MappedList(
                fields.five,
                lambda value: types.SimpleNamespace(one=value.one, two=value.two),
            ),
            six=pp.MappedList(fields.six, memoryview),
            seven=pp.MappedList(fields.seven or (), int),
            eight=pp.MappedList(fields.eight, lambda empty: empty),
        )
        self.check_builder(lists.ListFields, lists_builder, fields)

        # a builder with a list of itself, mapped by a fn that calls itself
        tree: lists.Tree = lists.Tree(
            1,
            (lists.Tree(2, (lists.Tree(3, ()), lists.Tree(4, ()))), lists.Tree(5, ())),
        )
        self.check_builder(lists.Tree, tree_builder(tree), tree)

        # a list of builders of a fixed size, which are written back to back
        points: list[boxing.Point] = [boxing.Point(1, 2), boxing.Point(2**31 - 1, 0)]
        self.check_builder(
            boxing.BoxedPoints,
            types.SimpleNamespace(
                points=pp.MappedList(
                    points, lambda point: types.SimpleNamespace(point=point)
                )
            ),
            boxing.BoxedPoints(tuple(boxing.BoxedPoint(point) for point in points)),
        )

        # a case of a variant
        polygon: Any = shapes.ShapeTwoPolygon(loose(pp.MappedList([3, 4], int)))
        self.check_builder(shapes.ShapeTwo, polygon, shapes.ShapeTwoPolygon((3, 4)))

    def test_variants(self) -> None:
        """A case of a variant is its own builder, and its value is any value of its view."""
        self.check_builder(shapes.Shape, shapes.ShapeCircle(0), shapes.ShapeCircle(0))
        square: Any = shapes.ShapeSquare(loose(PointRef(Point(1, 2).encode())))
        self.check_builder(shapes.Shape, square, shapes.ShapeSquare(Point(1, 2)))

        # a case of each kind of type
        three: Any = cases.ListCasesThree(
            loose(pp.MappedMap(["b", "a"], lambda key: (key, ord(key))))
        )
        native: cases.ListCases = cases.ListCasesThree(pp.FrozenMap({"a": 97, "b": 98}))
        self.check_builder(cases.ListCases, three, native)
        four: Any = cases.ListCasesFour(loose(pp.MappedSet(["b", "a"], str)))
        self.check_builder(cases.ListCases, four, cases.ListCasesFour(frozenset("ab")))
        named: Any = cases.NamedCasesOne(
            loose(cases.GeneralCasesRef(cases.GeneralCasesOne(True).encode()))
        )
        self.check_builder(
            cases.NamedCases, named, cases.NamedCasesOne(cases.GeneralCasesOne(True))
        )

        # a boxed case holds the builder of its value
        number: boxing.Expression = boxing.ExpressionNumber(-7)
        negate: Any = boxing.ExpressionNegate(
            loose(boxing.ExpressionRef(number.encode()))
        )
        self.check_builder(boxing.Expression, negate, boxing.ExpressionNegate(number))
        everything: Any = boxing.ExpressionAll(
            loose(pp.MappedList([number, negate], lambda case: case))
        )
        self.check_builder(
            boxing.Expression,
            everything,
            boxing.ExpressionAll((number, boxing.ExpressionNegate(number))),
        )

    def test_sources_of_values(self) -> None:
        """An optional value holds the builder of its value, and a mapped map or set is sorted."""
        value: Any = message_builder(
            optional_fields.ListFields,
            one=pp.Some(memoryview(b"\x01\x02\x03")),
            two=pp.Some(memoryview(b"\x04\x05")),
            three=pp.Some(pp.MappedMap(["b", "a"], lambda key: (key, ord(key)))),
        )
        native: optional_fields.ListFields = optional_fields.ListFields(
            one=pp.Some(b"\x01\x02\x03"),
            two=pp.Some(b"\x04\x05"),
            three=pp.Some(pp.FrozenMap({"a": 97, "b": 98})),
        )
        self.check_builder(optional_fields.ListFields, value, native)
        absent: optional_fields.ListFields = optional_fields.ListFields(
            one=pp.Some(None), two=pp.Some(None), three=pp.Some(None)
        )
        self.check_builder(
            optional_fields.ListFields,
            message_builder(
                optional_fields.ListFields,
                one=pp.Some(None),
                two=pp.Some(None),
                three=pp.Some(None),
            ),
            absent,
        )

        # two entries of a mapped map with the same key, or two elements of a mapped set
        repeated: list[tuple[Any, pp.Reason]] = [
            (
                cases.ListCasesThree(loose(pp.MappedMap("ab", lambda _: ("k", 1)))),
                pp.Reason.INVALID_MAP,
            ),
            (
                cases.ListCasesFour(loose(pp.MappedSet("ab", lambda _: "x"))),
                pp.Reason.INVALID_SET,
            ),
        ]
        for case, reason in repeated:
            with self.assertRaises(pp.EncodeError) as context:
                pp.encode(cases.ListCases, case)
            self.assertEqual(context.exception.reason, reason)

        # a mapped map maps each entry once, and finds a value by its key
        mapped: pp.MappedMap[str, str, int] = pp.MappedMap(
            ["b", "a"], lambda key: (key, ord(key))
        )
        self.assertEqual(mapped["a"], 97)
        self.assertEqual(dict(mapped.items()), {"a": 97, "b": 98})
        self.assertEqual(mapped, {"a": 97, "b": 98})
