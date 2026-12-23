"""The `f16` and `f128` types: an `f16` is a `float`, and an `f128` is a `pp.Float128`."""

from __future__ import annotations

import dataclasses
import itertools
import math
import struct
import sys
import unittest
from typing import Any

import proto_packet as pp

from proto_packet_test.numbers import floats
from tests.support import check_codec, check_decode_error

QUAD_MAX: int = 0x7FFE_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF
"""The bits of the largest `f128`."""

QUAD_ONE: int = 0x3FFF << 112
"""The bits of the `f128` 1."""

QUAD_NAN: int = 0x7FFF_8000 << 96
"""The bits of the one NaN of an `f128`."""

SIGN: int = 1 << 127
"""The sign bit of an `f128`."""


def half(bits: int) -> float:
    """Gets the `f16` of the `bits`."""
    value: float = struct.unpack("<e", bits.to_bytes(2, "little"))[0]
    return value


def half_bits(value: float) -> int:
    """Gets the bits of the `f16` the `value` is written as."""
    return int.from_bytes(floats.FloatCaseHalf(value).encode()[2:], "little")


def quad(bits: int) -> pp.Float128:
    """Gets the `f128` of the `bits`."""
    return pp.Float128.from_bits(bits)


def fields(**changes: Any) -> floats.FloatFields:
    """Gets the fields with every float 0 and every collection empty, but the `changes`."""
    zeros = floats.FloatFields(
        0.0,
        quad(0),
        None,
        None,
        (),
        (quad(0), quad(0)),
        frozenset(),
        pp.FrozenMap(),
        (),
        (),
    )
    return dataclasses.replace(zeros, **changes)


class TestFloats(unittest.TestCase):
    """The `f16` and `f128` types."""

    def test_half_conversions(self) -> None:
        """An `f16` is written as the nearest `f16` to its `float`, with ties to even."""
        test_cases: list[tuple[float, int]] = [
            (1.0, 0x3C00),
            (-2.0, 0xC000),
            (0.1, 0x2E66),
            (65504.0, 0x7BFF),
            (65519.99, 0x7BFF),
            (2.0**-24, 0x0001),
            (2.0**-25, 0x0000),
            (2.0**-25 * 1.000001, 0x0001),
            (3.0 * 2.0**-25, 0x0002),
            (2.0**-14, 0x0400),
            (2.0**-14 - 2.0**-24, 0x03FF),
            (1.0 + 2.0**-11, 0x3C00),
            (1.0 + 3.0 * 2.0**-11, 0x3C02),
            (-0.0, 0x0000),
            (math.nan, 0x7E00),
            (-math.nan, 0x7E00),
            (math.inf, 0x7C00),
            (-math.inf, 0xFC00),
            (1e-300, 0x0000),
        ]
        for value, bits in test_cases:
            with self.subTest(value):
                self.assertEqual(half_bits(value), bits)

        # a finite `float` past the largest `f16` isn't written
        for value in [65520.0, 1e10, -1e10]:
            with self.subTest(value), self.assertRaises(pp.EncodeError):
                floats.FloatCaseHalf(value).encode()

    def test_half_values(self) -> None:
        """Each `f16` is decoded exactly, and its JSON reads back to it."""
        for bits in range(0x10000):
            data: bytes = b"\x01\x00" + bits.to_bytes(2, "little")
            if bits == 0x8000 or (bits & 0x7FFF > 0x7C00 and bits != 0x7E00):
                with self.assertRaises(pp.DecodeError, msg=f"{bits:#06x}"):
                    floats.FloatCase.decode(data)
                continue
            case = floats.FloatCase.decode(data)
            self.assertEqual(case.encode(), data, f"{bits:#06x}")
            self.assertEqual(
                floats.FloatCase.from_json(case.to_json()).encode(),
                data,
                f"{bits:#06x}",
            )

    def test_half_text(self) -> None:
        """An `f16` is the number of its shortest decimal, and its JSON reads the nearest `f16`."""
        test_cases: list[tuple[int, str]] = [
            (0x2E66, "0.1"),
            (0x7BFF, "65500.0"),
            (0x3C01, "1.001"),
            (0x0001, "6e-8"),
            (0x8001, "-6e-8"),
            (0xFC00, '"-Infinity"'),
        ]
        for bits, text in test_cases:
            with self.subTest(text):
                case = floats.FloatCaseHalf(half(bits))
                check_codec(
                    self,
                    case,
                    b"\x01\x00" + bits.to_bytes(2, "little"),
                    f'{{"Half":{text}}}',
                )
        self.assertEqual(floats.FloatCaseHalf(0.1).to_json(), '{"Half":0.1}')
        self.assertEqual(floats.FloatCaseHalf(math.nan).to_json(), '{"Half":"NaN"}')

        # a number is read as the nearest `f16`, and one past the largest is rejected
        test_cases = [(0x2E66, "0.1000001"), (0x7BFF, "65519"), (0x3C00, "1")]
        for bits, text in test_cases:
            with self.subTest(text):
                read = floats.FloatCase.from_json(f'{{"Half":{text}}}')
                self.assertEqual(read, floats.FloatCaseHalf(half(bits)))
        for text in ["65520", "1e300", "1e400", '"0.1"', "true"]:
            with self.subTest(text), self.assertRaises(pp.JsonError):
                floats.FloatCase.from_json(f'{{"Half":{text}}}')

    def test_half_order(self) -> None:
        """An `f16` is ordered by number, with the NaN last."""
        ordered: list[float] = [
            -math.inf,
            -1.0,
            half(0x8001),
            0.0,
            half(0x0001),
            math.inf,
            math.nan,
        ]
        value = fields(seven=frozenset(reversed(ordered)))
        self.assertIn(
            '"seven":["-Infinity",-1.0,-6e-8,0.0,6e-8,"Infinity","NaN"]',
            value.to_json(),
        )

    def test_quad_conversions(self) -> None:
        """A `float` is exact as an `f128`, and an `f128` is the nearest `float`."""
        test_cases: list[tuple[float, int]] = [
            (1.0, QUAD_ONE),
            (-1.0, QUAD_ONE | SIGN),
            (0.5, 0x3FFE << 112),
            (-0.0, 0),
            (math.nan, QUAD_NAN),
            (math.inf, 0x7FFF << 112),
            (5e-324, (16383 - 1074) << 112),
            (sys.float_info.max, (0x43FE << 112) | ((1 << 112) - (1 << 60))),
        ]
        for value, bits in test_cases:
            with self.subTest(value):
                self.assertEqual(pp.Float128(value).bits, bits)
                back: float = float(pp.Float128(value))
                self.assertTrue(
                    back == value or (math.isnan(back) and math.isnan(value))
                )

        # the nearest `float`, with ties to even
        tie: int = QUAD_ONE | 1 << 59
        epsilon: float = sys.float_info.epsilon
        nearest: list[tuple[int, float]] = [
            (tie, 1.0),
            (tie | 1, 1.0 + epsilon),
            (tie | 1 << 60, 1.0 + 2.0 * epsilon),
            (QUAD_MAX, math.inf),
            (QUAD_MAX | SIGN, -math.inf),
            (1, 0.0),
            ((16383 - 1075) << 112, 0.0),
            (((16383 - 1075) << 112) | 1, 5e-324),
            ((0x43FE << 112) | ((1 << 112) - (1 << 59)), math.inf),
        ]
        for bits, value in nearest:
            with self.subTest(hex(bits)):
                self.assertEqual(float(quad(bits)), value)
        self.assertTrue(math.isnan(float(quad(QUAD_NAN))))

    def test_quad_text(self) -> None:
        """An `f128` is the text of its shortest decimal, laid out like an `f64` in JSON."""
        test_cases: list[tuple[int, str]] = [
            (0, "0.0"),
            (QUAD_ONE, "1.0"),
            (QUAD_ONE | SIGN, "-1.0"),
            (0x3FFB_9999_9999_9999_9999_9999_9999_999A, "0.1"),
            (0x3FFE << 112, "0.5"),
            (QUAD_NAN, "NaN"),
            (0x7FFF << 112, "Infinity"),
            (0xFFFF << 112, "-Infinity"),
        ]
        for bits, text in test_cases:
            with self.subTest(text):
                self.assertEqual(str(quad(bits)), text)
                self.assertEqual(pp.Float128(text), quad(bits))
        texts: list[tuple[str, str]] = [
            ("1e15", "1000000000000000.0"),
            ("1e16", "1e+16"),
            ("12345.678", "12345.678"),
            ("0.00001", "0.00001"),
            ("0.000001", "1e-6"),
            ("-1.5e-300", "-1.5e-300"),
            (
                "1.189731495357231765085759326628007e4932",
                "1.189731495357231765085759326628007e+4932",
            ),
            ("6.475175119438025110924438958227647e-4966", "6e-4966"),
            ("1e5000", "Infinity"),
            ("-1e5000", "-Infinity"),
            ("1e-5000", "0.0"),
            ("1e99999999999", "Infinity"),
            ("-0", "0.0"),
            ("0012.50", "12.5"),
            ("3.3e-4966", "6e-4966"),
            ("3.2e-4966", "0.0"),
        ]
        for text, expected in texts:
            with self.subTest(text):
                self.assertEqual(str(pp.Float128(text)), expected)
        self.assertEqual(
            pp.Float128("1.189731495357231765085759326628007e4932").bits, QUAD_MAX
        )
        self.assertEqual(pp.Float128("6e-4966").bits, 1)
        self.assertEqual(pp.Float128(2**113 + 1).bits, pp.Float128(2**113).bits)
        self.assertEqual(repr(pp.Float128("0.1")), "Float128('0.1')")

        # every edge, and the `f128` of each `float` read back from its text
        edges: list[int] = [
            QUAD_NAN,
            0x7FFF << 112,
            0xFFFF << 112,
            QUAD_MAX,
            1,
            (1 << 112) - 1,
            0,
            QUAD_ONE | SIGN,
        ]
        for bits in edges:
            with self.subTest(hex(bits)):
                self.assertEqual(pp.Float128(str(quad(bits))), quad(bits))
        for value in [0.1, 1 / 3, 2 / 3, 1e-310, 123456789.0, sys.float_info.max]:
            with self.subTest(value):
                float128 = pp.Float128(value)
                self.assertEqual(pp.Float128(str(float128)), float128)

        # text that isn't a number is rejected
        for text in [
            "",
            "-",
            "1.",
            ".5",
            "1e",
            "1e+",
            "+1",
            " 1",
            "1 ",
            "0x1",
            "inf",
            "nan",
        ]:
            with self.subTest(text), self.assertRaises(ValueError):
                pp.Float128(text)

    def test_quad_validation_and_order(self) -> None:
        """`-0.0` and any NaN but the one NaN aren't an `f128`, which is ordered by number."""
        for bits in [
            SIGN,
            QUAD_NAN | 1,
            QUAD_NAN | SIGN,
            (0x7FFF << 112) | 1,
            1 << 128,
        ]:
            with self.subTest(hex(bits)), self.assertRaises(ValueError):
                pp.Float128.from_bits(bits)
        ordered: list[pp.Float128] = [
            pp.Float128("-Infinity"),
            quad(QUAD_ONE | SIGN),
            quad(0),
            quad(1),
            pp.Float128("Infinity"),
            pp.Float128("NaN"),
        ]
        for low, high in itertools.pairwise(ordered):
            self.assertLess(low, high)
        self.assertEqual(sorted([*ordered[3:], *ordered[:3]]), ordered)
        self.assertNotEqual(quad(1), quad(2))
        self.assertEqual(len({quad(1), quad(1), pp.Float128("NaN")}), 2)

    def test_validation(self) -> None:
        """`-0.0` and a NaN with the wrong bits are rejected wherever they are."""
        one: bytes = (0x3C00).to_bytes(2, "little")
        for bits in [0x8000, 0x7E01, 0xFE00]:
            bad: bytes = bits.to_bytes(2, "little")
            with self.subTest(hex(bits)):
                for cls, data in [
                    (floats.Halves, one + bad),
                    (floats.FloatCase, b"\x01\x00" + bad),
                ]:
                    check_decode_error(self, cls, data, pp.Reason.INVALID_FLOAT)
        quad_one: bytes = QUAD_ONE.to_bytes(16, "little")
        for bits in [SIGN, QUAD_NAN | 1]:
            bad = bits.to_bytes(16, "little")
            with self.subTest(hex(bits)):
                for cls, data in [
                    (floats.Quads, quad_one + bad),
                    (floats.FloatCase, b"\x02\x00" + bad),
                ]:
                    check_decode_error(self, cls, data, pp.Reason.INVALID_FLOAT)

        # the fields of a struct, and of a message
        value = fields(
            one=1.0, two=quad(QUAD_ONE), three=1.0, six=(quad(QUAD_ONE),) * 2
        )
        encoded: bytes = value.encode()
        for offset, size in [(0, 2), (2, 16), (18, 2), (36, 16)]:
            with self.subTest(offset):
                invalid: bytearray = bytearray(encoded)
                invalid[offset : offset + size] = bytes(size - 1) + b"\x80"
                check_decode_error(
                    self, floats.FloatFields, bytes(invalid), pp.Reason.INVALID_FLOAT
                )
        message: bytes = floats.FloatMessage(two=quad(QUAD_ONE)).encode()
        invalid_message: bytes = message[:-16] + SIGN.to_bytes(16, "little")
        check_decode_error(
            self, floats.FloatMessage, invalid_message, pp.Reason.INVALID_FLOAT
        )

    def test_json(self) -> None:
        """An `f128` is never a JSON number, and a map of `f128` keys is a list of entries."""
        message = floats.FloatMessage(
            one=0.1,
            two=pp.Float128("0.1"),
            three=(pp.Float128("NaN"), pp.Float128("-Infinity"), quad(QUAD_MAX)),
        )
        self.assertEqual(
            message.to_json(),
            '{"one":0.1,"two":"0.1","three":["NaN","-Infinity",'
            '"1.189731495357231765085759326628007e+4932"]}',
        )
        for text in ['{"Quad":0.1}', '{"Quad":"0.1x"}', '{"Quad":1}']:
            with self.subTest(text), self.assertRaises(pp.JsonError):
                floats.FloatCase.from_json(text)
        value = fields(
            seven=frozenset([1.0]), eight=pp.FrozenMap({quad(QUAD_ONE): 1.0})
        )
        self.assertIn('"eight":[["1.0",1.0]]', value.to_json())
        with self.assertRaises(pp.EncodeError):
            floats.FloatCaseQuad(1.0).encode()  # type: ignore[arg-type]

    def test_encoding(self) -> None:
        """An `f16` and an `f128` are their little-endian bits."""
        self.assertEqual(floats.FloatCaseHalf(1.0).encode(), b"\x01\x00\x00\x3c")
        self.assertEqual(
            floats.FloatCaseQuad(quad(QUAD_ONE)).encode(),
            b"\x02\x00" + QUAD_ONE.to_bytes(16, "little"),
        )
