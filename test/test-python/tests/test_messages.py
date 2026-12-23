"""The messages: absent fields, tags, and the fields a message doesn't know."""

from __future__ import annotations

import unittest

import proto_packet as pp

from proto_packet_test.messages import empty, fields, optional_fields, tags, versions
from tests.support import check_codec, check_decode_error


class TestMessages(unittest.TestCase):
    """The messages."""

    def test_empty(self) -> None:
        """A message with no fields present is no bytes."""
        check_codec(self, fields.IntegerFields(), b"", "{}")
        check_codec(self, empty.Empty(), b"", "{}")

    def test_fields(self) -> None:
        """A message is its tags, the ends of its fields and then its fields, in the order of tags."""
        value = fields.IntegerFields(one=255, three=1)
        data: bytes = bytes.fromhex("0000050000000000000005000000ff01000000")
        check_codec(self, value, data, '{"one":255,"three":1}')
        self.assertIsNone(value.two)

    def test_header_errors(self) -> None:
        """A message without a field, or with ends out of order, isn't read."""
        check_decode_error(
            self, fields.IntegerFields, bytes(10), pp.Reason.INVALID_MESSAGE
        )
        check_decode_error(self, fields.IntegerFields, bytes(9), pp.Reason.TOO_SHORT)
        data: bytes = bytes.fromhex("0000050000000000000003000000ff01000000")
        check_decode_error(self, fields.IntegerFields, data, pp.Reason.INVALID_END)

    def test_high_tags(self) -> None:
        """A tag above 64 is in the list of high tags, after the bits of the others."""
        value = tags.EdgeTags(min=1, max=2)
        data: bytes = bytes.fromhex("01000100000000000000ffff08000000") + bytes.fromhex(
            "0100000002000000"
        )
        check_codec(self, value, data, '{"min":1,"max":2}')

    def test_unknown_fields(self) -> None:
        """A field the message doesn't know is kept, and written back where its tag goes."""
        two = versions.VersionTwo(is_new=True, id=7, score=1.5, name="n", notes=("a",))
        one: versions.VersionOne = versions.VersionOne.decode(two.encode())
        self.assertEqual(one.id, 7)
        self.assertEqual(one.name, "n")
        self.assertEqual([field.tag for field in one.unknown_fields], [1, 3, 5])
        self.assertEqual(one.encode(), two.encode())
        self.assertEqual(versions.VersionTwo.decode(one.encode()), two)
        text: str = one.to_json()
        self.assertEqual(
            text, '{"id":7,"name":"n","1":"AQ==","3":"AADAPw==","5":"AQAAAGE="}'
        )
        self.assertEqual(versions.VersionOne.from_json(text), one)
        self.assertEqual(versions.VersionTwo.from_json(text), two)

    def test_unknown_field_errors(self) -> None:
        """An unknown field with a tag the message knows, or a repeated one, isn't written."""
        for unknown in [
            (pp.UnknownField(2, b""),),
            (pp.UnknownField(1, b""), pp.UnknownField(1, b"")),
        ]:
            with self.subTest(unknown), self.assertRaises(pp.EncodeError):
                versions.VersionOne(unknown_fields=unknown).encode()

    def test_optional_values(self) -> None:
        """A field of an optional type is in a `pp.Some`, so a present `None` isn't absent."""
        value = optional_fields.GeneralFields(one=pp.Some(False), four=pp.Some(None))
        self.assertEqual(optional_fields.GeneralFields.decode(value.encode()), value)
        self.assertEqual(value.to_json(), '{"one":false,"four":null}')
        self.assertEqual(
            optional_fields.GeneralFields.from_json('{"one":false,"four":null}'), value
        )

    def test_json_names(self) -> None:
        """A known field is also read from the text of its tag and the base-64 of its bytes."""
        value = fields.IntegerFields(one=5)
        self.assertEqual(fields.IntegerFields.from_json('{"1":"BQ=="}'), value)
        self.assertEqual(
            fields.IntegerFields.from_json('{"one":null}'), fields.IntegerFields()
        )
        for text in ['{"one":5,"1":"BQ=="}', '{"one":5,"one":5}', '{"1":"BQ"}']:
            with self.subTest(text), self.assertRaises(pp.JsonError):
                fields.IntegerFields.from_json(text)
