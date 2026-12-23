"""The forms of the bytes of each vector: its `Ref`, its `Buf`, its `Mut` and a builder of it."""

from __future__ import annotations

import dataclasses
import itertools
import unittest
import uuid
from collections import defaultdict
from collections.abc import Buffer
from typing import Any

import proto_packet as pp

from proto_packet_test.structs import fields
from tests.forms import builder, case_method, check_read
from tests.support import Vector, changes, vectors

ID: uuid.UUID = uuid.UUID("00112233-4455-6677-8899-aabbccddeeff")


def constructs(cls: type[Any], data: Buffer) -> bool:
    """Checks if a form of the `cls` is created from the `data`, or fails to decode it."""
    try:
        cls(data)
    except pp.DecodeError:
        return False
    return True


def by_type() -> dict[str, list[Vector]]:
    """Gets the vectors of each type."""
    groups: dict[str, list[Vector]] = defaultdict(list)
    for vector in vectors():
        groups[vector.type_name].append(vector)
    return groups


def mut_fields(mut: type[Any]) -> list[str]:
    """Gets the fields the `Mut` class sets: those of a fixed size."""
    return [name for name, member in vars(mut).items() if isinstance(member, property)]


class TestForms(unittest.TestCase):
    """The forms of the bytes of each vector."""

    def test_refs(self) -> None:
        """A `Ref` reads each field of a vector like it decodes, and is its bytes."""
        for vector in vectors():
            with self.subTest(vector.type_name, json=vector.json):
                cls: type[Any] = vector.type()
                ref_cls: type[Any] = vector.form("Ref")
                native: Any = pp.decode(cls, vector.data)
                ref: Any = ref_cls(vector.data)
                check_read(self, native, ref, vector.type_name)
                self.assertEqual(pp.encode(cls, ref.decode()), vector.data)
                self.assertEqual(ref.encode(), vector.data)
                self.assertEqual(bytes(ref), vector.data)
                self.assertEqual(ref, ref_cls(bytearray(vector.data)))
                self.assertEqual(pp.encode(cls, ref), vector.data)

    def test_bufs(self) -> None:
        """A `Buf` is made from the bytes, the native value and the `Ref` of a vector alike."""
        for vector in vectors():
            with self.subTest(vector.type_name, json=vector.json):
                cls: type[Any] = vector.type()
                buf_cls: type[Any] = vector.form("Buf")
                native: Any = pp.decode(cls, vector.data)
                ref: Any = vector.form("Ref")(vector.data)
                sources: list[Any] = [vector.data, memoryview(vector.data), native, ref]
                for buf in [buf_cls(source) for source in sources]:
                    self.assertEqual(buf.encode(), vector.data)
                    self.assertEqual(pp.encode(cls, buf.decode()), vector.data)
                    self.assertEqual(buf, ref)
                    self.assertEqual(buf_cls(buf), buf)
                    check_read(self, native, buf, vector.type_name)

    def test_builders(self) -> None:
        """A builder of the fields of a vector, with mapped lists, sets and maps, encodes to it."""
        for vector in vectors():
            with self.subTest(vector.type_name, json=vector.json):
                cls: type[Any] = vector.type()
                value: Any = builder(pp.decode(cls, vector.data))
                self.assertEqual(pp.encode(cls, value), vector.data)
                self.assertEqual(vector.form("Buf")(value).encode(), vector.data)

    def test_one_encoding(self) -> None:
        """A `Ref`, a `Buf` and a `Mut` are made from each change of a vector iff it decodes."""
        for vector in vectors():
            with self.subTest(vector.type_name, json=vector.json):
                cls: type[Any] = vector.type()
                forms: list[type[Any]] = [vector.form("Ref"), vector.form("Buf")]
                is_struct: bool = issubclass(cls, pp.Struct)
                for changed in changes(vector.data):
                    decodes: bool = constructs(cls.decode, changed)
                    for form in forms:
                        self.assertEqual(constructs(form, changed), decodes, changed)
                    if is_struct:
                        mut: type[Any] = vector.form("Mut")
                        self.assertEqual(constructs(mut, bytearray(changed)), decodes)
                    if decodes:
                        ref: Any = forms[0](changed)
                        self.assertEqual(pp.encode(cls, ref.decode()), changed)

    def test_struct_and_message_setters(self) -> None:
        """A `Buf` set to the fields of another vector of its type is the encoding of that native
        value, whether a field is set in place or the bytes are written again."""
        counts: dict[str, int] = defaultdict(int)
        for name, group in by_type().items():
            cls: type[Any] = group[0].type()
            if issubclass(cls, pp.Variant):
                continue
            for first, second in itertools.product(group, repeat=2):
                with self.subTest(name, first=first.json, second=second.json):
                    other: Any = pp.decode(cls, second.data)
                    for source in [other, group[0].form("Ref")(second.data)]:
                        self.check_setters(first, source, counts)
        self.assertGreater(counts["same size"], 0)
        self.assertGreater(counts["new size"], 0)
        self.assertGreater(counts["added"], 0)
        self.assertGreater(counts["removed"], 0)

    def check_setters(
        self, vector: Vector, source: Any, counts: dict[str, int]
    ) -> None:
        """Sets each field of the `Buf` of the `vector` to the field of the `source`."""
        cls: type[Any] = vector.type()
        native: Any = pp.decode(cls, vector.data)
        buf: Any = vector.form("Buf")(vector.data)
        for field in dataclasses.fields(native):
            if field.name == "unknown_fields":
                continue
            before: Any = getattr(native, field.name)
            value: Any = getattr(source, field.name)
            size: int = len(buf.encode())
            setattr(buf, field.name, value)
            native = dataclasses.replace(native, **{field.name: value})
            data: bytes = pp.encode(cls, native)
            self.assertEqual(buf.encode(), data, field.name)
            check_read(self, pp.decode(cls, data), buf, field.name)
            counts["same size" if len(data) == size else "new size"] += 1
            if before is None and value is not None:
                counts["added"] += 1
            if before is not None and value is None:
                counts["removed"] += 1

    def test_variant_setters(self) -> None:
        """A `Buf` set to the case of another vector of its type is that vector."""
        for name, group in by_type().items():
            cls: type[Any] = group[0].type()
            if not issubclass(cls, pp.Variant):
                continue
            for first, second in itertools.product(group, repeat=2):
                with self.subTest(name, first=first.json, second=second.json):
                    case: Any = pp.decode(cls, second.data)
                    setter: str | None = case_method(case, "set_")
                    if setter is None:
                        continue
                    buf: Any = first.form("Buf")(first.data)
                    if hasattr(case, "value"):
                        getattr(buf, setter)(case.value)
                    else:
                        getattr(buf, setter)()
                    self.assertEqual(buf.encode(), second.data)
                    check_read(self, case, buf, name)

    def test_muts(self) -> None:
        """A `Mut` sets each fixed-size field in place, in the bytes it is made from."""
        for name, group in by_type().items():
            cls: type[Any] = group[0].type()
            if not issubclass(cls, pp.Struct):
                continue
            mut_cls: type[Any] = group[0].form("Mut")
            for first, second in itertools.product(group, repeat=2):
                with self.subTest(name, first=first.json, second=second.json):
                    native: Any = pp.decode(cls, first.data)
                    other: Any = pp.decode(cls, second.data)
                    data: bytearray = bytearray(first.data)
                    mut: Any = mut_cls(data)
                    for field in mut_fields(mut_cls):
                        value: Any = getattr(other, field)
                        setattr(mut, field, value)
                        native = dataclasses.replace(native, **{field: value})
                        self.assertEqual(bytes(data), pp.encode(cls, native), field)
                        check_read(self, native, mut, name)

    def test_mut_needs_bytes_that_change(self) -> None:
        """A `Mut` isn't made from bytes that can't change, and doesn't set the tail."""
        data: bytes = fields.GeneralFields(True, ID, "c", "text").encode()
        with self.assertRaises(TypeError):
            fields.GeneralFieldsMut(data)
        mut = fields.GeneralFieldsMut(bytearray(data))
        mut.one = False
        self.assertFalse(mut.one)
        tail: Any = mut
        with self.assertRaises(AttributeError):
            tail.four = "other"
