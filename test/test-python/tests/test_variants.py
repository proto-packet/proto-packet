"""The variants: their cases, cases without a value, and the cases a variant doesn't know."""

from __future__ import annotations

import unittest

import proto_packet as pp

from proto_packet_test.structs.nested import Point
from proto_packet_test.variants import empty_cases, shapes
from tests.support import check_codec, check_decode_error


class TestVariants(unittest.TestCase):
    """The variants."""

    def test_cases(self) -> None:
        """A case is its tag number and its value, and its JSON is an object of its name and its value."""
        check_codec(
            self, shapes.ShapeCircle(5), bytes.fromhex("010005000000"), '{"Circle":5}'
        )
        check_codec(
            self,
            shapes.ShapeSquare(Point(1, 2)),
            bytes.fromhex("02000100000002000000"),
            '{"Square":{"x":1,"y":2}}',
        )
        check_codec(
            self, shapes.ShapeText("ab"), bytes.fromhex("03006162"), '{"Text":"ab"}'
        )
        self.assertIsInstance(shapes.ShapeCircle(5), shapes.Shape)

    def test_decode_as_case(self) -> None:
        """A variant decodes any case, and a case decodes only itself."""
        data: bytes = shapes.ShapeCircle(5).encode()
        self.assertEqual(shapes.Shape.decode(data), shapes.ShapeCircle(5))
        self.assertEqual(shapes.ShapeCircle.decode(data), shapes.ShapeCircle(5))
        with self.assertRaises(pp.DecodeError):
            shapes.ShapeText.decode(data)

    def test_empty_cases(self) -> None:
        """A case without a value is its tag number, and its JSON is its name."""
        check_codec(self, empty_cases.ValueNone(), b"\x01\x00", '"None"')
        check_codec(self, empty_cases.SignalStop(), b"\x02\x00", '"Stop"')
        check_decode_error(
            self, empty_cases.Signal, b"\x02\x00\x00", pp.Reason.TOO_LONG
        )
        self.assertEqual(
            pp.from_json(empty_cases.Signal, '{"Stop":null}'), empty_cases.SignalStop()
        )

    def test_unknown_cases(self) -> None:
        """A case the variant doesn't know is kept as its tag number and its bytes, and written back."""
        two: bytes = bytes.fromhex("05000300000004000000")
        value = shapes.Shape.decode(two)
        self.assertEqual(
            value, shapes.ShapeUnrecognized(5, bytes.fromhex("0300000004000000"))
        )
        check_codec(self, value, two, '{"5":"AwAAAAQAAAA="}')
        with self.assertRaises(pp.EncodeError):
            shapes.ShapeUnrecognized(1, b"").encode()

    def test_errors(self) -> None:
        """A tag number of 0, a missing one or a case that is no case isn't read."""
        check_decode_error(self, shapes.Shape, b"\x00\x00", pp.Reason.INVALID_VARIANT)
        check_decode_error(self, shapes.Shape, b"\x01", pp.Reason.TOO_SHORT)
        check_decode_error(self, shapes.Shape, b"", pp.Reason.TOO_SHORT)
        for text in [
            "{}",
            '{"Circle":1,"Text":"a"}',
            '"Circle"',
            '{"Hexagon":1}',
            '"Unknown"',
        ]:
            with self.subTest(text), self.assertRaises(pp.JsonError):
                pp.from_json(shapes.Shape, text)

    def test_empty_variant(self) -> None:
        """A variant without cases still keeps the cases it doesn't know."""
        value = shapes.Empty.decode(b"\x07\x00\x01")
        self.assertEqual(value, shapes.EmptyUnrecognized(7, b"\x01"))
        self.assertEqual(value.encode(), b"\x07\x00\x01")
