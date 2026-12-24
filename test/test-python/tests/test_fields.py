"""The fields of a message by tag number, known or not, which each form gets and removes."""

from __future__ import annotations

import dataclasses
import itertools
import unittest
from typing import Any

import proto_packet as pp
from proto_packet import support as pps

from proto_packet_test.messages import empty, nested, optional_fields, tags, versions
from tests.forms import check_read
from tests.support import message, vectors

FIELDS: dict[int, bytes] = {
    1: bytes.fromhex("01000000"),
    2: bytes.fromhex("02000000"),
    64: b"",
    65: bytes.fromhex("010203"),
    65_535: bytes.fromhex("04000000"),
}
"""The fields that the messages are made of, as values by tag number in order.

- The tags are on both sides of 64, which is the last one that is a bit.
- Each type knows some of the fields, and the values of the others can be any bytes.
"""

ABSENT_TAGS: list[int] = [-1, 0, 4, 63, 66, 65_536]
"""The tag numbers that none of the messages has."""


def without(fields: dict[int, bytes], tag: int) -> bytes:
    """Gets the bytes of a message with the `fields`, except the one with the `tag`."""
    return message({other: fields[other] for other in fields if other != tag})


def names_by_tag(native: Any) -> dict[int, str]:
    """Gets the names of the present attributes of the `native` message, by tag number.

    - The tag number of an attribute is from the bytes of a message with only that attribute.
    """
    names: dict[int, str] = {}
    for field in dataclasses.fields(native):
        value: Any = getattr(native, field.name)
        if value is not None and field.name != "unknown_fields":
            data: bytes = type(native)(**{field.name: value}).encode()
            ((tag, _, _),) = pps.message_fields(data, 0, len(data))
            names[tag] = field.name
    return names


def redact(cls: type[pp.Message], data: bytes, tag: int) -> bytes:
    """Removes the field with the `tag` from the bytes of a message of any type."""
    return cls.decode(data).without_field(tag).encode()


class TestFields(unittest.TestCase):
    """The fields of a message by tag number."""

    def check_type(self, module: Any, name: str, known: set[int]) -> None:
        """Checks the forms of each message of the type that has some of the `FIELDS`.

        - The type knows the fields with the `known` tags, whose values are a `u32`.
        """
        cls: type[Any] = getattr(module, name)
        ref_cls: type[Any] = getattr(module, name + "Ref")
        buf_cls: type[Any] = getattr(module, name + "Buf")
        for present in itertools.product([False, True], repeat=len(FIELDS)):
            fields: dict[int, bytes] = dict(itertools.compress(FIELDS.items(), present))
            data: bytes = message(fields)
            native: Any = cls.decode(data)
            for tag in [*FIELDS, *ABSENT_TAGS]:
                with self.subTest(name, tags=list(fields), tag=tag):
                    is_present: bool = tag in fields
                    value: Any = fields.get(tag)
                    if is_present and tag in known:
                        value = int.from_bytes(fields[tag], "little")
                    buf: Any = buf_cls(data)
                    for form in [native, ref_cls(data), buf]:
                        self.assertIs(type(form.get_field(tag)), type(value))
                        self.assertEqual(form.get_field(tag), value)

                    rest: Any = native.without_field(tag)
                    self.assertEqual(rest.encode(), without(fields, tag))
                    self.assertEqual(rest is native, not is_present)
                    self.assertIs(buf.remove_field(tag), is_present)
                    self.assertEqual(buf.encode(), without(fields, tag))

            with self.subTest(name, tags=list(fields)):
                expected: bytes = message(
                    {tag: fields[tag] for tag in fields if tag in known}
                )
                rest = native.without_unknown_fields()
                self.assertEqual(rest.encode(), expected)
                self.assertEqual(rest is native, expected == data)
                buf = buf_cls(data)
                buf.remove_unknown_fields()
                self.assertEqual(buf.encode(), expected)
                self.assertEqual(native.encode(), data)

    def test_some_known_fields(self) -> None:
        """A type that knows one of the fields, and a field that is always absent."""
        self.check_type(versions, "VersionOne", {2, 4})

    def test_high_known_fields(self) -> None:
        """A type that knows the fields with the smallest and the largest tag number."""
        self.check_type(tags, "EdgeTags", {1, 65_535})

    def test_no_known_fields(self) -> None:
        """A type that knows no fields."""
        self.check_type(empty, "Empty", set())

    def test_vectors(self) -> None:
        """Each form of a vector gets a field like its attribute, and removes it from its bytes."""
        count: int = 0
        for vector in vectors():
            cls: type[Any] = vector.type()
            if not issubclass(cls, pp.Message):
                continue
            with self.subTest(vector.type_name, json=vector.json):
                data: bytes = vector.data
                native: Any = cls.decode(data)
                ref: Any = vector.form("Ref")(data)
                names: dict[int, str] = names_by_tag(native)
                fields: dict[int, bytes] = {
                    tag: data[s:e]
                    for tag, s, e in pps.message_fields(data, 0, len(data))
                }
                self.assertEqual(message(fields), data)
                for tag, value in fields.items():
                    if tag in names:
                        attribute: Any = getattr(native, names[tag])
                        self.assertIs(native.get_field(tag), attribute)
                        check_read(self, attribute, ref.get_field(tag), names[tag])
                    else:
                        self.assertEqual(native.get_field(tag), value)
                        self.assertEqual(ref.get_field(tag), value)

                    self.assertEqual(redact(cls, data, tag), without(fields, tag))
                    buf: Any = vector.form("Buf")(data)
                    self.assertTrue(buf.remove_field(tag))
                    self.assertEqual(buf.encode(), without(fields, tag))
                    count += 1
        self.assertGreater(count, 0)

    def test_nested_messages(self) -> None:
        """A message in a field keeps the fields it doesn't know."""
        label: bytes = message({1: b"text", 2: b"unknown"})
        data: bytes = message({3: label, 6: b"unknown"})
        expected: bytes = message({3: label})

        native: nested.NamedFields = nested.NamedFields.decode(data)
        self.assertEqual(native.without_unknown_fields().encode(), expected)

        buf: nested.NamedFieldsBuf = nested.NamedFieldsBuf(data)
        buf.remove_unknown_fields()
        self.assertEqual(buf.encode(), expected)

    def test_optional_values(self) -> None:
        """A field of an optional type is present when its value is absent."""
        native = optional_fields.GeneralFields(one=pp.Some(True), four=pp.Some(None))
        buf = optional_fields.GeneralFieldsBuf(native)
        forms: list[Any] = [native, buf]
        for form in forms:
            self.assertEqual(form.get_field(1), pp.Some(True))
            self.assertEqual(form.get_field(4), pp.Some(None))
            self.assertIsNone(form.get_field(3))
        expected = optional_fields.GeneralFields(one=pp.Some(True))
        self.assertEqual(native.without_field(4), expected)
        self.assertTrue(buf.remove_field(4))
        self.assertFalse(buf.remove_field(4))
        self.assertEqual(buf.encode(), expected.encode())

    def test_unknown_field_order(self) -> None:
        """The unknown fields of a native message can be in any order."""
        unknown: list[pp.UnknownField] = [
            pp.UnknownField(tag, bytes([tag])) for tag in (9, 1, 70, 5)
        ]
        native = versions.VersionOne(id=7, unknown_fields=tuple(unknown))
        for field in unknown:
            self.assertEqual(native.get_field(field.tag), field.value)
        rest: versions.VersionOne = native.without_field(1)
        self.assertEqual([field.tag for field in rest.unknown_fields], [9, 70, 5])
        self.assertEqual(rest.id, 7)
