"""The `p8`, `p16` and `p32` types: a `pp.Probability8`, `pp.Probability16` or `pp.Probability32`."""

from __future__ import annotations

import itertools
import math
import unittest

import proto_packet as pp

from proto_packet_test.numbers import probabilities
from tests.support import check_codec

P8 = pp.Probability8
P16 = pp.Probability16
P32 = pp.Probability32

type Probability = pp.Probability8 | pp.Probability16 | pp.Probability32
"""A probability of any width."""


class TestProbabilities(unittest.TestCase):
    """The `p8`, `p16` and `p32` types."""

    def test_conversions(self) -> None:
        """A number is the nearest probability, clamped from 0 to 1, and its bits are exact."""
        test_cases: list[tuple[type[Probability], float, int]] = [
            (P8, 0.0, 0),
            (P8, 1.0, 0xFF),
            (P8, 0.5, 128),
            (P8, 0.25, 64),
            (P8, 1 / 255, 1),
            (P8, 0.51 / 255, 1),
            (P8, 0.49 / 255, 0),
            (P8, -1.0, 0),
            (P8, 2.0, 0xFF),
            (P8, -math.inf, 0),
            (P8, math.inf, 0xFF),
            (P8, math.nan, 0),
            (P16, 0.5, 0x8000),
            (P16, 1.0, 0xFFFF),
            (P32, 0.5, 0x8000_0000),
            (P32, 1.0, 0xFFFF_FFFF),
            (P32, 1e-300, 0),
        ]
        for cls, value, bits in test_cases:
            with self.subTest(cls.__name__, value=value):
                self.assertEqual(cls(value).bits, bits)
                self.assertEqual(cls.from_bits(bits).bits, bits)
        self.assertEqual(float(P8.from_bits(0xFF)), 1.0)
        self.assertEqual(float(P8.from_bits(0)), 0.0)
        self.assertEqual(float(P16.from_bits(0x8000)), 0x8000 / 0xFFFF)

        # every probability reads back from its number
        for bits in range(0x10000):
            self.assertEqual(P16(float(P16.from_bits(bits))).bits, bits)
        for bits in range(0x100):
            self.assertEqual(P8(float(P8.from_bits(bits))).bits, bits)
        for bits in [0, 1, 2, 0x7FFF_FFFF, 0x8000_0000, 0xFFFF_FFFE, 0xFFFF_FFFF]:
            self.assertEqual(P32(float(P32.from_bits(bits))).bits, bits)

        # bits out of range aren't a probability
        out_of_range: list[tuple[type[Probability], int]] = [
            (P8, 0x100),
            (P16, 0x10000),
            (P32, 1 << 32),
            (P8, -1),
        ]
        for width, bits in out_of_range:
            with self.subTest(width.__name__, bits=bits), self.assertRaises(ValueError):
                width.from_bits(bits)

    def test_order(self) -> None:
        """A probability is ordered by its bits, and equals only one of its own width."""
        ordered: list[pp.Probability8] = [P8.from_bits(b) for b in [0, 1, 128, 0xFF]]
        for low, high in itertools.pairwise(ordered):
            self.assertLess(low, high)
            self.assertGreater(high, low)
        self.assertEqual(P8(0.5), P8.from_bits(128))
        self.assertEqual(hash(P8(0.5)), hash(P8.from_bits(128)))
        self.assertNotEqual(P8(0.0), P16(0.0))
        self.assertEqual(repr(P8(1.0)), "Probability8(1.0)")

    def test_json(self) -> None:
        """A probability is its nearest number, and a number from 0 to 1 is read as the nearest."""
        check_codec(
            self,
            probabilities.ProbabilityCaseEight(P8(1.0)),
            b"\x01\x00\xff",
            '{"Eight":1.0}',
        )
        check_codec(
            self,
            probabilities.ProbabilityCaseThirtyTwo(P32(0.0)),
            b"\x02\x00" + bytes(4),
            '{"ThirtyTwo":0.0}',
        )
        self.assertEqual(
            probabilities.ProbabilityCaseEight(P8(0.5)).to_json(),
            '{"Eight":0.5019607843137255}',
        )
        test_cases: list[tuple[str, int]] = [
            ("1", 0xFF),
            ("0", 0),
            ("0.5", 128),
            ("0.25", 64),
            ("1e-300", 0),
        ]
        for text, bits in test_cases:
            with self.subTest(text):
                case = probabilities.ProbabilityCase.from_json(f'{{"Eight":{text}}}')
                self.assertEqual(
                    case, probabilities.ProbabilityCaseEight(P8.from_bits(bits))
                )
        for text in ["-0.1", "1.01", "2", "-1", '"0.5"', "true", "null", '"NaN"']:
            with self.subTest(text), self.assertRaises(pp.JsonError):
                probabilities.ProbabilityCase.from_json(f'{{"Eight":{text}}}')

    def test_values(self) -> None:
        """A probability of another width or a number isn't written."""
        for value in [P16(0.5), 0.5, 128]:
            with self.subTest(value), self.assertRaises(pp.EncodeError):
                probabilities.ProbabilityCaseEight(value).encode()  # type: ignore[arg-type]
            with self.subTest(value), self.assertRaises(pp.EncodeError):
                probabilities.ProbabilityCaseEight(value).to_json()  # type: ignore[arg-type]

    def test_fields(self) -> None:
        """Each field is its little-endian bits, and a map of probability keys is a list of entries."""
        value = probabilities.ProbabilityFields(
            P8.from_bits(1),
            P16.from_bits(0x0203),
            P32.from_bits(0x0405_0607),
            None,
            (P32(1.0),),
            (P16(0.0), P16(0.5), P16(1.0)),
            pp.FrozenMap({P8(1.0): P32(0.0), P8(0.0): P32(1.0)}),
            (probabilities.Odds(P16(0.25), P16(0.75)),),
        )
        data: bytes = value.encode()
        self.assertEqual(data[:7], bytes.fromhex("01030207060504"))
        self.assertEqual(probabilities.ProbabilityFields.decode(data), value)
        text: str = value.to_json()
        self.assertIn('"seven":[[0.0,1.0],[1.0,0.0]]', text)
        self.assertEqual(probabilities.ProbabilityFields.from_json(text), value)
        self.assertEqual(
            probabilities.Odds(P16.from_bits(1), P16.from_bits(2)).encode(),
            bytes.fromhex("01000200"),
        )
