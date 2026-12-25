"""The `bigint` type: an `int` of any size."""

from __future__ import annotations

import dataclasses
import unittest

import proto_packet as pp

from proto_packet_test.numbers import big_ints
from tests.support import check_codec, check_decode_error


def zeros() -> big_ints.BigIntFields:
    """Gets the fields with every integer 0 and every collection empty."""
    return big_ints.BigIntFields(0, None, (), (0, 0), frozenset(), pp.FrozenMap())


class TestBigInts(unittest.TestCase):
    """The `bigint` type."""

    def test_encoding(self) -> None:
        """A `bigint` is its fewest little-endian two's complement bytes, and 0 has none."""
        test_cases: list[tuple[int, str]] = [
            (0, ""),
            (1, "01"),
            (-1, "ff"),
            (127, "7f"),
            (128, "8000"),
            (255, "ff00"),
            (-128, "80"),
            (-129, "7fff"),
            (32767, "ff7f"),
            (32768, "008000"),
            (-32768, "0080"),
            (2**63, "000000000000008000"),
            (-(2**63), "0000000000000080"),
            (2**128 - 1, "ffffffffffffffffffffffffffffffff00"),
        ]
        for value, hex_text in test_cases:
            with self.subTest(value):
                check_codec(
                    self,
                    big_ints.BigIntCaseValue(value),
                    b"\x01\x00" + bytes.fromhex(hex_text),
                    f'{{"Value":"{value}"}}',
                )
        for value in [2**1000, -(2**1000), 10**300 + 7]:
            with self.subTest(value):
                case = big_ints.BigIntCaseValue(value)
                self.assertEqual(big_ints.BigIntCase.decode(case.encode()), case)

    def test_validation(self) -> None:
        """More bytes than the fewest fail to decode."""
        for hex_text in ["00", "7f00", "ffff", "80ff", "000000", "ff80ff"]:
            with self.subTest(hex_text):
                data: bytes = b"\x01\x00" + bytes.fromhex(hex_text)
                check_decode_error(
                    self, big_ints.BigIntCase, data, pp.Reason.INVALID_BIG_INT
                )
        for value in [1.0, "1", None]:
            with self.subTest(value), self.assertRaises(pp.EncodeError):
                big_ints.BigIntCaseValue(value).encode()  # type: ignore[arg-type]

    def test_json(self) -> None:
        """A `bigint` is its decimal text, and an integer number of up to 64 bits is read too."""
        test_cases: list[tuple[str, int]] = [
            ("-5", -5),
            ('"-5"', -5),
            ('"0"', 0),
            ('"-0"', 0),
            (str(2**64 - 1), 2**64 - 1),
            (str(-(2**63)), -(2**63)),
            (f'"{2**300}"', 2**300),
        ]
        for text, value in test_cases:
            with self.subTest(text):
                case = big_ints.BigIntCase.from_json(f'{{"Value":{text}}}')
                self.assertEqual(case, big_ints.BigIntCaseValue(value))
        for text in [
            '"1.5"',
            '""',
            "1.5",
            '"+1"',
            '"1e3"',
            '" 1"',
            '"-"',
            "true",
            "1e3",
            str(2**64),
            str(-(2**63) - 1),
        ]:
            with self.subTest(text), self.assertRaises(pp.JsonError):
                big_ints.BigIntCase.from_json(f'{{"Value":{text}}}')

    def test_order(self) -> None:
        """A `bigint` is ordered as a number, and a map of `bigint` keys is an object."""
        value = dataclasses.replace(
            zeros(),
            five=frozenset([1000, -1, 0, 5, -300]),
            six=pp.FrozenMap({256: 1, -256: 2, 0: 3}),
        )
        text: str = value.to_json()
        self.assertIn('"five":["-300","-1","0","5","1000"]', text)
        self.assertIn('"six":{"-256":"2","0":"3","256":"1"}', text)
        self.assertEqual(big_ints.BigIntFields.from_json(text), value)
        self.assertEqual(big_ints.BigIntFields.decode(value.encode()), value)

    def test_fields(self) -> None:
        """A `bigint` field is in the tail of a struct, and an optional one has a presence bit."""
        value = dataclasses.replace(zeros(), one=-129, two=0, three=(1, 0, -1))
        self.assertEqual(big_ints.BigIntFields.decode(value.encode()), value)
        absent = big_ints.BigIntFields.decode(zeros().encode())
        self.assertIsNone(absent.two)
        message = big_ints.BigIntMessage(
            one=0, two=(2**64,), three=pp.FrozenMap({-1: "a"})
        )
        check_codec(
            self,
            message,
            message.encode(),
            '{"one":"0","two":["18446744073709551616"],"three":{"-1":"a"}}',
        )
