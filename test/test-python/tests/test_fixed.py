"""The `fixed<P, S>` type: a `decimal.Decimal` of at most `P` digits, `S` after the point."""

from __future__ import annotations

import dataclasses
import decimal
import unittest

import proto_packet as pp

from proto_packet_test.numbers import fixed
from tests.support import check_codec, check_decode_error

D = decimal.Decimal

MAX_38: int = 10**38 - 1
"""The largest scaled integer of 38 digits."""


def small(scaled: int) -> bytes:
    """Gets the bytes of the `Small` case, a `fixed<10, 2>`, of the `scaled` integer."""
    return b"\x01\x00" + scaled.to_bytes(8, "little", signed=True)


def large(scaled: int) -> bytes:
    """Gets the bytes of the `Large` case, a `fixed<38, 10>`, of the `scaled` integer."""
    return b"\x02\x00" + scaled.to_bytes(16, "little", signed=True)


def zeros() -> fixed.FixedFields:
    """Gets the fields with every decimal 0 and every collection empty."""
    return fixed.FixedFields(
        D(0), D(0), D(0), D(0), None, (), (D(0), D(0)), frozenset(), pp.FrozenMap(), ()
    )


class TestFixed(unittest.TestCase):
    """The `fixed<P, S>` type."""

    def test_text(self) -> None:
        """A decimal has exactly `S` digits after the point, and one `0` before it at least."""
        test_cases: list[tuple[int, str]] = [
            (0, "0.00"),
            (1250, "12.50"),
            (-5, "-0.05"),
            (-100, "-1.00"),
            (9_999_999_999, "99999999.99"),
            (-9_999_999_999, "-99999999.99"),
        ]
        for scaled, text in test_cases:
            with self.subTest(text):
                case = fixed.FixedCaseSmall(D(text))
                check_codec(self, case, small(scaled), f'{{"Small":"{text}"}}')
                decoded = fixed.FixedCase.decode(small(scaled))
                self.assertEqual(str(getattr(decoded, "value", None)), text)
        self.assertEqual(
            fixed.FixedCase.decode(large(-MAX_38)).to_json(),
            '{"Large":"-9999999999999999999999999999.9999999999"}',
        )
        message = fixed.FixedMessage(two=D(MAX_38))
        self.assertEqual(message.to_json(), f'{{"two":"{"9" * 38}"}}')

        # fewer digits after the point and an integer number are read, and nothing is rounded
        texts: list[tuple[str, int | None]] = [
            ('"12"', 1200),
            ('"12.5"', 1250),
            ('"-0"', 0),
            ('"-0.00"', 0),
            ('"007.10"', 710),
            ("-7", -700),
            ('"12.505"', None),
            ('"100000000"', None),
            ("10000000000", None),
            ('""', None),
            ('"-"', None),
            ('"12."', None),
            ('".5"', None),
            ('"+1"', None),
            ('"1e2"', None),
            ('" 1"', None),
            ('"1-"', None),
            ('"1.2.3"', None),
            ("7.5", None),
            ('"x"', None),
        ]
        for text, expected in texts:
            with self.subTest(text):
                json: str = f'{{"Small":{text}}}'
                if expected is None:
                    with self.assertRaises(pp.JsonError):
                        fixed.FixedCase.from_json(json)
                else:
                    read = fixed.FixedCase.from_json(json)
                    self.assertEqual(read.encode(), small(expected))

    def test_values(self) -> None:
        """A decimal or an `int` is written without rounding, and is ordered by number."""
        self.assertEqual(fixed.FixedCaseSmall(D("12.5")).encode(), small(1250))
        self.assertEqual(fixed.FixedCaseSmall(12).encode(), small(1200))  # type: ignore[arg-type]
        self.assertEqual(fixed.FixedCaseSmall(D("1.2E+3")).encode(), small(120_000))
        for value in [
            D("12.505"),
            D("100000000"),
            D("-100000000"),
            D("NaN"),
            D("Infinity"),
            D("1E+1000000"),
            0.5,
            True,
        ]:
            with self.subTest(value), self.assertRaises(pp.EncodeError):
                fixed.FixedCaseSmall(value).encode()  # type: ignore[arg-type]

        # it is ordered by number, and a decoded decimal has `S` digits after the point
        value = dataclasses.replace(
            zeros(),
            eight=frozenset([D(5), D(-3), D("0")]),
            nine=pp.FrozenMap({D("0.5"): D(1), D("-1"): D(2)}),
        )
        text: str = value.to_json()
        self.assertIn('"eight":["-3","0","5"]', text)
        self.assertIn('"nine":{"-1.00":"2.00000","0.50":"1.00000"}', text)
        decoded = fixed.FixedFields.decode(value.encode())
        self.assertEqual(decoded, value)
        self.assertEqual(str(decoded.nine[D("0.5")]), "1.00000")

    def test_validation(self) -> None:
        """A scaled integer of more than `P` digits is rejected wherever it is."""
        one: bytes = (100).to_bytes(8, "little", signed=True)
        for scaled in [10_000_000_000, -10_000_000_000, -(2**63)]:
            bad: bytes = scaled.to_bytes(8, "little", signed=True)
            with self.subTest(scaled):
                check_decode_error(
                    self, fixed.Prices, one + bad, pp.Reason.INVALID_FIXED
                )
                check_decode_error(
                    self, fixed.FixedCase, small(scaled), pp.Reason.INVALID_FIXED
                )
        for scaled in [MAX_38 + 1, -MAX_38 - 1, 2**127 - 1]:
            with self.subTest(scaled):
                check_decode_error(
                    self, fixed.FixedCase, large(scaled), pp.Reason.INVALID_FIXED
                )

        # the fields of a struct
        data: bytes = zeros().encode()
        test_cases: list[tuple[int, bytes]] = [
            (0, (10**18).to_bytes(8, "little")),
            (8, (10**19).to_bytes(16, "little")),
            (24, (MAX_38 + 1).to_bytes(16, "little")),
            (40, (10).to_bytes(8, "little")),
        ]
        for offset, bad in test_cases:
            with self.subTest(offset):
                invalid: bytes = data[:offset] + bad + data[offset + len(bad) :]
                check_decode_error(
                    self, fixed.FixedFields, invalid, pp.Reason.INVALID_FIXED
                )

    def test_encoding(self) -> None:
        """A decimal of at most 18 digits is a little-endian `i64`, and of more an `i128`."""
        self.assertEqual(fixed.FixedCaseSmall(D("12.50")).encode(), small(1250))
        self.assertEqual(fixed.FixedCaseLarge(D("-1")).encode(), large(-10_000_000_000))
        self.assertEqual(
            fixed.Prices(D(1), D(2)).encode(), small(100)[2:] + small(200)[2:]
        )
