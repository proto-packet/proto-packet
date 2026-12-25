"""What the tests share: the test vectors and the check that a value has one encoding."""

from __future__ import annotations

import importlib
import json
import re
import unittest
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import proto_packet as pp

VECTORS: Path = Path(__file__).parents[2] / "vectors" / "encodings.jsonl"
"""The test vectors the Rust tests record, which every language checks."""

INVALID_VECTORS: Path = Path(__file__).parents[2] / "vectors" / "invalid.jsonl"
"""The invalid test vectors, written by hand, which every language's reader rejects."""

JSON_VECTORS: Path = Path(__file__).parents[2] / "vectors" / "json.jsonl"
"""The JSON test vectors, written by hand, which every language reads alike."""

RENAMES: dict[str, str] = {"renames.NodeRef": "renames.NodeLink"}
"""The types renamed in Python, by their names in the schema."""


@dataclass(frozen=True)
class Vector:
    """A test vector: a value of a type, as its JSON and its bytes."""

    type_name: str
    """The name of the type in the schema. (ex: `structs.fields.Point`)"""

    json: str
    """The JSON text."""

    data: bytes
    """The encoded bytes."""

    def form(self, form: str) -> type[Any]:
        """Gets the class of the `form` of the type. (ex: `Ref`)"""
        type_name: str = RENAMES.get(self.type_name, self.type_name)
        mod_path, _, name = type_name.rpartition(".")
        module: Any = importlib.import_module(f"proto_packet_test.{mod_path}")
        cls: type[Any] = getattr(module, name + form)
        return cls

    def type(self) -> type[Any]:
        """Gets the class of the type, in the generated package of the test schema."""
        return self.form("")


def vectors() -> list[Vector]:
    """Gets every test vector."""
    with VECTORS.open(encoding="utf-8") as file:
        lines: list[dict[str, str]] = [json.loads(line) for line in file]
    return [
        Vector(line["type"], line["json"], bytes.fromhex(line["hex"])) for line in lines
    ]


@dataclass(frozen=True)
class InvalidVector:
    """An invalid test vector: bytes of a type, and the reason they fail to decode."""

    type_name: str
    """The name of the type in the schema. (ex: `numbers.floats.FloatCase`)"""

    data: bytes
    """The bytes."""

    reason: pp.Reason
    """The reason, from the name of the Rust error. (ex: `InvalidFloat`)"""

    def form(self, form: str) -> type[Any]:
        """Gets the class of the `form` of the type. (ex: `Ref`)"""
        return Vector(self.type_name, "", self.data).form(form)

    def type(self) -> type[Any]:
        """Gets the class of the type, in the generated package of the test schema."""
        return self.form("")


def invalid_vectors() -> list[InvalidVector]:
    """Gets every invalid test vector."""
    with INVALID_VECTORS.open(encoding="utf-8") as file:
        lines: list[dict[str, str]] = [json.loads(line) for line in file]
    return [
        InvalidVector(
            line["type"],
            bytes.fromhex(line["hex"]),
            pp.Reason[re.sub(r"(?<!^)(?=[A-Z])", "_", line["error"]).upper()],
        )
        for line in lines
    ]


@dataclass(frozen=True)
class JsonVector:
    """A JSON test vector: a text of a type that reads to the bytes, or that isn't read without them.

    - Without a text, the bytes are of a value that has no JSON.
    """

    type_name: str
    """The name of the type in the schema. (ex: `structs.nested.Point`)"""

    json: str | None
    """The JSON text, or `None` if the value has none."""

    data: bytes | None
    """The encoded bytes of the value, or `None` if the text isn't read."""

    def type(self) -> type[Any]:
        """Gets the class of the type, in the generated package of the test schema."""
        return Vector(self.type_name, "", b"").type()


def json_vectors() -> list[JsonVector]:
    """Gets every JSON test vector."""
    with JSON_VECTORS.open(encoding="utf-8") as file:
        lines: list[dict[str, str]] = [json.loads(line) for line in file]
    return [
        JsonVector(
            line["type"],
            line.get("json"),
            bytes.fromhex(line["hex"]) if "hex" in line else None,
        )
        for line in lines
    ]


def changes(data: bytes) -> list[bytes]:
    """Gets each change of the `data`: every flipped bit, every shorter prefix and a `0` appended."""
    result: list[bytes] = []
    for offset in range(len(data)):
        for bit in range(8):
            changed: bytearray = bytearray(data)
            changed[offset] ^= 1 << bit
            result.append(bytes(changed))
        result.append(data[:offset])
    result.append(data + b"\0")
    return result


def check_one_encoding(test: unittest.TestCase, cls: type[Any], data: bytes) -> None:
    """Checks that each change of the `data` fails to decode, or decodes to a value that encodes to
    exactly the changed bytes."""
    for changed in changes(data):
        try:
            value: Any = pp.decode(cls, changed)
        except pp.DecodeError:
            continue
        test.assertEqual(pp.encode(cls, value), changed)


def check_codec(test: unittest.TestCase, value: Any, data: bytes, text: str) -> None:
    """Checks the `value` encodes to the `data` and is written as the JSON `text`, and both read
    back to it."""
    cls: type[Any] = type(value)
    test.assertEqual(pp.encode(cls, value), data)
    test.assertEqual(pp.decode(cls, data), value)
    test.assertEqual(pp.to_json(cls, value), text)
    test.assertEqual(pp.from_json(cls, text), value)
    check_one_encoding(test, cls, data)


def check_decode_error(
    test: unittest.TestCase, cls: type[Any], data: bytes, reason: pp.Reason
) -> None:
    """Checks the `data` fails to decode with the `reason`."""
    with test.assertRaises(pp.DecodeError) as context:
        pp.decode(cls, data)
    test.assertEqual(context.exception.reason, reason)


def le16(value: int) -> bytes:
    """Gets the little-endian bytes of the `u16`."""
    return value.to_bytes(2, "little")


def le32(value: int) -> bytes:
    """Gets the little-endian bytes of the `u32`."""
    return value.to_bytes(4, "little")


def message(fields: dict[int, bytes]) -> bytes:
    """Gets the bytes of a message with the `fields`, which are values by tag number in order."""
    if not fields:
        return b""
    bits: int = sum(1 << (tag - 1) for tag in fields if tag <= 64)
    high: list[int] = [tag for tag in fields if tag > 64]
    data: bytes = le16(len(high)) + bits.to_bytes(8, "little")
    data += b"".join(map(le16, high))
    values: list[bytes] = list(fields.values())
    end: int = 4 * (len(values) - 1)
    for value in values[:-1]:
        end += len(value)
        data += le32(end)
    return data + b"".join(values)
