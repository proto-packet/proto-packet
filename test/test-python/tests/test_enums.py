"""The enums: their tag numbers, and the tag numbers they don't know."""

from __future__ import annotations

import enum
import unittest

import proto_packet as pp

from proto_packet_test.enums import cases, colors, fields
from tests.support import check_codec, check_decode_error


class TestEnums(unittest.TestCase):
    """The enums."""

    def test_cases(self) -> None:
        """An enum is an `enum.IntEnum` of its tag numbers, with its cases in upper snake case."""
        self.assertTrue(issubclass(colors.Color, enum.IntEnum))
        self.assertEqual(colors.Color.GREEN, 2)
        self.assertEqual(colors.Level.MAX, 65535)
        self.assertEqual(
            [case.name for case in cases.ManyCases], ["ONE", "TWO", "THREE"]
        )
        self.assertEqual(list(cases.NoCases), [])

    def test_codec(self) -> None:
        """An enum is the `u16` of its tag number, and its JSON is the name of its case."""
        self.assertEqual(pp.encode(colors.Color, colors.Color.BLUE), b"\x03\x00")
        self.assertEqual(pp.decode(colors.Color, b"\x03\x00"), colors.Color.BLUE)
        self.assertIs(pp.decode(colors.Color, b"\x03\x00"), colors.Color.BLUE)
        self.assertEqual(pp.to_json(colors.Color, colors.Color.BLUE), '"Blue"')
        self.assertEqual(pp.from_json(colors.Color, '"Blue"'), colors.Color.BLUE)
        self.assertEqual(pp.from_json(colors.Color, "3"), colors.Color.BLUE)

    def test_unknown_tags(self) -> None:
        """A tag number the enum doesn't know stays an `int`, and is written back as it is."""
        value = fields.EnumFields(4, 65535, 255, colors.Level.MAX)
        check_codec(
            self,
            value,
            bytes.fromhex("0400ffffffffff"),
            '{"one":4,"two":65535,"three":255,"four":"Max"}',
        )
        self.assertIsInstance(fields.EnumFields.decode(value.encode()).one, int)
        self.assertNotIsInstance(
            fields.EnumFields.decode(value.encode()).one, colors.Color
        )

    def test_invalid_tags(self) -> None:
        """A tag number of 0 isn't read, and one out of the range of a `u16` isn't written."""
        check_decode_error(self, colors.Color, b"\x00\x00", pp.Reason.INVALID_ENUM)
        check_decode_error(
            self,
            fields.EnumFields,
            bytes.fromhex("00000000000100"),
            pp.Reason.INVALID_ENUM,
        )
        for tag in [0, 65536, -1]:
            with self.subTest(tag), self.assertRaises(pp.EncodeError):
                pp.encode(colors.Color, tag)
        for text in ['"Purple"', "0", "65536", '"01"', "1.0", "null"]:
            with self.subTest(text), self.assertRaises(pp.JsonError):
                pp.from_json(colors.Color, text)

    def test_optional(self) -> None:
        """An absent enum is zeros, since no tag number is 0."""
        value = fields.EnumFields(colors.Color.RED, None, 0, colors.Level.LOW)
        check_codec(
            self,
            value,
            bytes.fromhex("01000000000100"),
            '{"one":"Red","three":0,"four":"Low"}',
        )

    def test_map_keys(self) -> None:
        """An enum is a JSON key as the name of its case, in the order of its tag numbers."""
        value = fields.EnumCollections(
            (colors.Color.RED, 9),
            (colors.Color.BLUE, colors.Color.GREEN, colors.Color.RED),
            pp.FrozenMap({colors.Level.HIGH: colors.Color.RED, colors.Level.LOW: 7}),
            None,
        )
        self.assertIn('"three":{"Low":7,"High":"Red"}', value.to_json())
        self.assertEqual(fields.EnumCollections.decode(value.encode()), value)
        self.assertEqual(fields.EnumCollections.from_json(value.to_json()), value)
