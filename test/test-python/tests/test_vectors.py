"""The test vectors: each decodes, encodes and reads its JSON to exactly what the Rust code does."""

from __future__ import annotations

import unittest
from typing import Any

import proto_packet as pp

from tests.support import (
    check_decode_error,
    check_one_encoding,
    invalid_vectors,
    json_vectors,
    vectors,
)


class TestVectors(unittest.TestCase):
    """The test vectors."""

    def test_vectors(self) -> None:
        """Each vector decodes to a value with its JSON, which encodes to its bytes."""
        for vector in vectors():
            with self.subTest(vector.type_name, json=vector.json):
                cls: type[Any] = vector.type()
                value: Any = pp.decode(cls, vector.data)
                self.assertEqual(pp.to_json(cls, value), vector.json)
                self.assertEqual(pp.encode(cls, value), vector.data)
                self.assertEqual(
                    pp.encode(cls, pp.from_json(cls, vector.json)), vector.data
                )

    def test_one_encoding(self) -> None:
        """Each change of the bytes of each vector fails or encodes back to exactly itself."""
        for vector in vectors():
            with self.subTest(vector.type_name, json=vector.json):
                check_one_encoding(self, vector.type(), vector.data)

    def test_invalid_vectors(self) -> None:
        """Each invalid vector fails to decode with its reason, and so does its `Ref`."""
        for vector in invalid_vectors():
            with self.subTest(vector.type_name, hex=vector.data.hex()):
                check_decode_error(self, vector.type(), vector.data, vector.reason)
                with self.assertRaises(pp.DecodeError):
                    vector.form("Ref")(vector.data)

    def test_json_vectors(self) -> None:
        """The text of each JSON vector reads to its bytes, or one of them is missing."""
        for vector in json_vectors():
            with self.subTest(vector.type_name, json=vector.json):
                cls: type[Any] = vector.type()
                if vector.json is None:
                    large: Any = pp.decode(cls, vector.data or b"")
                    with self.assertRaises(pp.EncodeError) as raised:
                        pp.to_json(cls, large)
                    self.assertEqual(raised.exception.reason, pp.Reason.TOO_LARGE)
                elif vector.data is None:
                    with self.assertRaises(pp.JsonError):
                        pp.from_json(cls, vector.json)
                else:
                    value: Any = pp.from_json(cls, vector.json)
                    self.assertEqual(pp.encode(cls, value), vector.data)
