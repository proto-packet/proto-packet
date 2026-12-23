"""The JSON text: numbers, bytes, optional values and what isn't read."""

from __future__ import annotations

import math
import unittest

import proto_packet as pp

from proto_packet_test.structs import fields, optional_values, plain
from proto_packet_test.structs.nested import Point
from proto_packet_test.variants.shapes import ShapeCircle


class TestJson(unittest.TestCase):
    """The JSON text."""

    def test_large_integers(self) -> None:
        """An integer of 64 bits or more is text, and is read from text or a number."""
        value = fields.IntegerFields(
            1, 2, 3, 2**64 - 1, 2**128 - 1, -1, -2, -3, -(2**63), -(2**127)
        )
        text: str = value.to_json()
        self.assertIn(
            '"four":"18446744073709551615","five":"340282366920938463463374607431768211455"',
            text,
        )
        self.assertEqual(fields.IntegerFields.from_json(text), value)
        numbers: str = text.replace('"18446744073709551615"', "18446744073709551615")
        self.assertEqual(fields.IntegerFields.from_json(numbers), value)
        for bad in ['"+-1"', '"1.0"', '" 1"', "1e3", '"18446744073709551616"']:
            with self.subTest(bad), self.assertRaises(pp.JsonError):
                fields.IntegerFields.from_json(
                    text.replace('"18446744073709551615"', bad)
                )

    def test_floats(self) -> None:
        """A float is a number, or text for NaN and the infinities."""
        value = fields.FloatFields(math.inf, -math.inf)
        self.assertEqual(value.to_json(), '{"one":"Infinity","two":"-Infinity"}')
        self.assertEqual(fields.FloatFields.from_json(value.to_json()), value)
        self.assertEqual(
            fields.FloatFields.from_json('{"one":1,"two":2}'),
            fields.FloatFields(1.0, 2.0),
        )
        self.assertEqual(plain.Wide(1e16, 1e-5).to_json(), '{"x":1e+16,"y":0.00001}')
        for bad in [
            '{"one":1e39,"two":0}',
            '{"one":NaN,"two":0}',
            '{"one":"nan","two":0}',
        ]:
            with self.subTest(bad), self.assertRaises(pp.JsonError):
                fields.FloatFields.from_json(bad)

    def test_bytes(self) -> None:
        """Bytes are padded base-64 text, and are also read from a list of numbers."""
        value = fields.ListFields(b"\x01\x02\x03", b"\xff", pp.FrozenMap({"a": 1}))
        self.assertEqual(value.to_json(), '{"one":"AQID","two":"/w==","three":{"a":1}}')
        self.assertEqual(
            fields.ListFields.from_json('{"one":[1,2,3],"two":[255],"three":{"a":1}}'),
            value,
        )
        for bad in ['"AQI="', '"AQIDBA=="', '"/w"']:
            with self.subTest(bad), self.assertRaises(pp.JsonError):
                fields.ListFields.from_json(f'{{"one":{bad},"two":"","three":{{}}}}')

    def test_optional_values(self) -> None:
        """An optional value is `null` or its value, and an optional optional value is `[]` or `[v]`."""
        value = optional_values.OptionalValues(
            (1, None),
            (None, "", "ab"),
            pp.FrozenMap({None: "none", 0: None}),
            pp.Some(None),
            None,
            (None, optional_values.Color.RED),
            (optional_values.ShapeCircle(1), None),
            (False, None),
        )
        text: str = value.to_json()
        self.assertIn('"four":null', text)
        self.assertNotIn('"five"', text)
        self.assertEqual(optional_values.OptionalValues.from_json(text), value)
        self.assertEqual(optional_values.OptionalValues.decode(value.encode()), value)

    def test_not_json(self) -> None:
        """Text that isn't JSON, or is JSON of another type, isn't read."""
        texts: list[str | bytes] = [
            "",
            "{",
            '{"x":1,"y":2} 3',
            "[1,2,]",
            '{"x":1,"y":2',
            b"\xff",
        ]
        for text in texts:
            with self.subTest(text), self.assertRaises(pp.JsonError):
                Point.from_json(text)
        with self.assertRaises(pp.JsonError):
            ShapeCircle.from_json('{"Text":"a"}')
        self.assertEqual(Point.from_json(b'{"x":1,"y":2}'), Point(1, 2))
