"""The `Buf` of a message: fields set in many orders keep it the encoding of the native message."""

from __future__ import annotations

import dataclasses
import unittest
from typing import Any

import proto_packet as pp

from proto_packet_test.messages.collections import Collections, CollectionsBuf
from proto_packet_test.messages.fields import IntegerFields, IntegerFieldsBuf


class Steps:
    """A generator of pseudo-random numbers, so a test goes through many orders of changes, the
    same ones each time."""

    def __init__(self, state: int) -> None:
        self.state: int = state

    def next(self, limit: int) -> int:
        """Gets the next number below the `limit`."""
        self.state = (
            self.state * 6_364_136_223_846_793_005 + 1_442_695_040_888_963_407
        ) % 2**64
        return (self.state >> 33) % limit

    def next_bits(self) -> int:
        """Gets the next number of 64 bits, from three steps."""
        return (self.next(1 << 31) << 33) | (self.next(1 << 31) << 2) | self.next(4)


def signed(value: int, bits: int) -> int:
    """Gets the signed integer of the low `bits` of the `value`."""
    value &= (1 << bits) - 1
    return value - (1 << bits) if value >> (bits - 1) else value


def wide(value: int) -> int:
    """Gets a number of 128 bits from the `value`, with the `value` as its high half."""
    return (value << 64) | (~value & (2**64 - 1))


class TestBufs(unittest.TestCase):
    """The `Buf` of a message."""

    def test_integer_fields(self) -> None:
        """A field that is added or removed moves the others, and the buf stays the encoding of the
        native message."""
        steps: Steps = Steps(7)
        for run in range(20):
            native: IntegerFields = IntegerFields()
            buf: IntegerFieldsBuf = IntegerFieldsBuf(native)
            for step in range(100):
                field: int = steps.next(10)
                bits: int | None = steps.next_bits() if steps.next(3) != 0 else None
                value: int | None = None
                if bits is not None:
                    value = [
                        bits & 0xFF,
                        bits & 0xFFFF,
                        bits & 0xFFFF_FFFF,
                        bits,
                        wide(bits),
                        signed(bits, 8),
                        signed(bits, 16),
                        signed(bits, 32),
                        signed(bits, 64),
                        signed(wide(bits), 128),
                    ][field]
                name: str = dataclasses.fields(IntegerFields)[field].name
                change: dict[str, Any] = {name: value}
                native = dataclasses.replace(native, **change)
                setattr(buf, name, value)
                message: str = f"run: {run}, step: {step}"
                self.assertEqual(buf.encode(), native.encode(), message)
                self.assertEqual(buf, native, message)
            IntegerFieldsBuf(buf.encode())

    def test_collection_fields(self) -> None:
        """The values of a field of a variable size move too."""
        steps: Steps = Steps(11)
        for run in range(20):
            native: Collections = Collections()
            buf: CollectionsBuf = CollectionsBuf(native)
            for step in range(100):
                is_present: bool = steps.next(3) != 0
                length: int = steps.next(4)
                match steps.next(3):
                    case 0:
                        one = tuple(range(length)) if is_present else None
                        native = dataclasses.replace(native, one=one)
                        buf.one = one
                    case 1:
                        two = (
                            tuple("x" * i for i in range(length))
                            if is_present
                            else None
                        )
                        native = dataclasses.replace(native, two=two)
                        buf.two = two
                    case _:
                        four = (length,) * 3 if is_present else None
                        native = dataclasses.replace(native, four=four)
                        buf.four = four
                message: str = f"run: {run}, step: {step}"
                self.assertEqual(buf, native, message)
                self.assertEqual(buf.encode(), native.encode(), message)
            CollectionsBuf(buf.encode())

    def test_out_of_range(self) -> None:
        """A value out of the range of its type fails to be set, and the buf doesn't change."""
        buf: IntegerFieldsBuf = IntegerFieldsBuf(IntegerFields(one=1))
        for value in [256, -1]:
            with self.assertRaises(pp.EncodeError) as context:
                buf.one = value
            self.assertEqual(context.exception.reason, pp.Reason.OUT_OF_RANGE)
        self.assertEqual(buf.decode(), IntegerFields(one=1))

    def test_unknown_fields(self) -> None:
        """A message keeps its unknown fields when its known fields are set."""
        unknown: tuple[pp.UnknownField, ...] = (pp.UnknownField(99, b"\x01\x02"),)
        buf: IntegerFieldsBuf = IntegerFieldsBuf(IntegerFields(unknown_fields=unknown))
        buf.one = 5
        buf.two = None
        buf.one = None
        buf.ten = -1
        self.assertEqual(buf.unknown_fields, unknown)
        self.assertEqual(buf.decode(), IntegerFields(ten=-1, unknown_fields=unknown))
