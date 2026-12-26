"""The structs: fields in whole bytes, bits, optional fields and the tail."""

from __future__ import annotations

import dataclasses
import math
import unittest
import uuid

import proto_packet as pp

from proto_packet_test.structs import fields, nested, optional_fields, plain, types
from proto_packet_test.structs.empty import Empty
from tests.support import check_codec, check_decode_error, le32

ID: uuid.UUID = uuid.UUID("00112233-4455-6677-8899-aabbccddeeff")


class TestStructs(unittest.TestCase):
    """The structs."""

    def test_fixed_size(self) -> None:
        """A struct of fixed-size fields is their bytes, back to back."""
        check_codec(self, nested.Point(1, 2), le32(1) + le32(2), '{"x":1,"y":2}')
        self.assertEqual(nested.Point(1, 2), nested.Point(x=1, y=2))
        check_decode_error(self, nested.Point, bytes(7), pp.Reason.TOO_SHORT)
        check_decode_error(self, nested.Point, bytes(9), pp.Reason.TOO_LONG)

    def test_empty(self) -> None:
        """An empty struct is no bytes, and its JSON is an empty object."""
        check_codec(self, Empty(), b"", "{}")

    def test_general_fields(self) -> None:
        """A `bool` is a bit, and the variable-size fields are the tail."""
        value = fields.GeneralFields(True, ID, "é", "text")
        data: bytes = ID.bytes + "é".encode("utf-32-le") + b"\x01" + b"text"
        text: str = '{"one":true,"two":"00112233-4455-6677-8899-aabbccddeeff","three":"é","four":"text"}'
        check_codec(self, value, data, text)

    def test_integer_ranges(self) -> None:
        """An integer out of the range of its type fails to encode."""
        value = fields.IntegerFields(256, 0, 0, 0, 0, 0, 0, 0, 0, 0)
        with self.assertRaises(pp.EncodeError) as context:
            value.encode()
        self.assertEqual(context.exception.reason, pp.Reason.OUT_OF_RANGE)
        with self.assertRaises(pp.EncodeError):
            fields.IntegerFields(0, 0, 0, 0, 2**128, 0, 0, 0, 0, 0).encode()

    def test_floats(self) -> None:
        """A NaN is written as the one NaN, and `-0.0` as `0.0`, which is the only one read."""
        value = fields.FloatFields(-0.0, math.nan)
        data: bytes = value.encode()
        self.assertEqual(data, bytes(4) + bytes.fromhex("000000000000f87f"))
        decoded: fields.FloatFields = fields.FloatFields.decode(data)
        self.assertEqual(math.copysign(1.0, decoded.one), 1.0)
        self.assertTrue(math.isnan(decoded.two))
        self.assertEqual(value.to_json(), '{"one":0.0,"two":"NaN"}')
        check_decode_error(
            self,
            fields.FloatFields,
            bytes.fromhex("00000080") + bytes(8),
            pp.Reason.INVALID_FLOAT,
        )
        check_decode_error(
            self,
            fields.FloatFields,
            bytes(4) + bytes.fromhex("010000000000f87f"),
            pp.Reason.INVALID_FLOAT,
        )

    def test_f32_text(self) -> None:
        """An `f32` is written in the shortest text that reads back to it as an `f32`."""
        value = plain.Vector(0.1, 1e-7, 3.4028234663852886e38)
        self.assertEqual(value.to_json(), '{"x":0.1,"y":1e-7,"z":3.4028235e+38}')
        self.assertEqual(
            plain.Vector.from_json(value.to_json()), plain.Vector.decode(value.encode())
        )

        # the ends of the values whose text needs no search for its digits
        for text in [
            "0.0009999999",
            "0.001",
            "0.12345679",
            "-0.5",
            "7846.4062",
            "9999999.0",
            "10000000.0",
        ]:
            value = plain.Vector(float(text), 0.0, 0.0)
            self.assertEqual(value.to_json(), f'{{"x":{text},"y":0.0,"z":0.0}}')

    def test_float_of_int(self) -> None:
        """An `int` in a float field is written as a float."""
        value = fields.FloatFields(5, -7)
        self.assertEqual(value.to_json(), '{"one":5.0,"two":-7.0}')

    def test_chars(self) -> None:
        """A `char` is a Unicode scalar value, so a surrogate is neither written nor read."""
        data: bytes = le32(0xD800) + le32(0x41)
        check_decode_error(self, plain.Letters, data, pp.Reason.INVALID_CHAR)
        with self.assertRaises(pp.EncodeError):
            plain.Letters("\ud800", "A").encode()
        check_codec(
            self,
            plain.Letters("😀", "A"),
            le32(0x1F600) + le32(0x41),
            '{"first":"😀","second":"A"}',
        )

    def test_strings(self) -> None:
        """A string is UTF-8, so other bytes aren't read."""
        check_codec(
            self,
            types.SpecialTypes(ID, ""),
            ID.bytes,
            '{"one":"00112233-4455-6677-8899-aabbccddeeff","two":""}',
        )
        check_decode_error(
            self, types.SpecialTypes, ID.bytes + b"\xff", pp.Reason.INVALID_UTF8
        )
        with self.assertRaises(pp.EncodeError):
            types.SpecialTypes(ID, "\ud800").encode()

    def test_unused_bits(self) -> None:
        """A bit the struct doesn't use is never set."""
        data: bytes = ID.bytes + le32(0x41) + b"\x02"
        check_decode_error(
            self, fields.GeneralFields, data, pp.Reason.INVALID_BIT_PADDING
        )

    def test_optional_fields(self) -> None:
        """An absent field has its presence bit clear and is zeros, or an empty entry of the tail."""
        absent = optional_fields.GeneralFields(None, None, None, None)
        check_codec(self, absent, bytes(21), "{}")
        present = optional_fields.GeneralFields(False, ID, "x", "")
        check_codec(
            self,
            present,
            ID.bytes + le32(0x78) + bytes([0b11101]),
            '{"one":false,"two":"00112233-4455-6677-8899-aabbccddeeff","three":"x","four":""}',
        )
        check_decode_error(
            self,
            optional_fields.GeneralFields,
            b"\x01" + bytes(20),
            pp.Reason.INVALID_OPTIONAL,
        )
        check_decode_error(
            self,
            optional_fields.GeneralFields,
            bytes(21) + b"x",
            pp.Reason.INVALID_OPTIONAL,
        )
        check_decode_error(
            self,
            optional_fields.GeneralFields,
            bytes(20) + b"\x02",
            pp.Reason.INVALID_OPTIONAL,
        )

    def test_nested(self) -> None:
        """A struct holds a fixed-size struct in its header, and a variable-size one in its tail."""
        value = nested.StructFields(
            nested.Point(1, 2), None, types.SpecialTypes(ID, "a"), None
        )
        decoded: nested.StructFields = nested.StructFields.decode(value.encode())
        self.assertEqual(decoded, value)
        self.assertEqual(nested.StructFields.from_json(value.to_json()), value)

    def test_json_array(self) -> None:
        """A struct is also read from a JSON array of its fields."""
        self.assertEqual(nested.Point.from_json("[3, 4]"), nested.Point(3, 4))
        with self.assertRaises(pp.JsonError):
            nested.Point.from_json("[3]")

    def test_json_errors(self) -> None:
        """A missing or repeated field isn't read, but an unknown one is skipped."""
        self.assertEqual(
            nested.Point.from_json('{"x":1,"y":2,"z":3}'), nested.Point(1, 2)
        )
        for text in [
            '{"x":1}',
            '{"x":1,"y":2,"y":3}',
            '{"x":"1","y":2}',
            '{"x":1.5,"y":2}',
            "[1, 2",
            "null",
        ]:
            with self.subTest(text), self.assertRaises(pp.JsonError):
                nested.Point.from_json(text)

    def test_hash_and_eq(self) -> None:
        """A struct is a frozen dataclass, so it is hashable and equal by its fields."""
        self.assertEqual(
            len({nested.Point(1, 2), nested.Point(1, 2), nested.Point(2, 1)}), 2
        )
        self.assertNotEqual(nested.Point(1, 2), plain.Padded(1, 2))
        with self.assertRaises(dataclasses.FrozenInstanceError):
            nested.Point(1, 2).__setattr__("x", 3)
