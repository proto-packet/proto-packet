"""What the tests of the forms share: the check that a form reads a value, and the builder of one."""

from __future__ import annotations

import dataclasses
import math
import re
import types
import unittest
from typing import Any

import proto_packet as pp


def check_read(test: unittest.TestCase, native: Any, read: Any, path: str) -> None:
    """Checks the value a form `read` is the `native` value, in the form of a `Ref`."""
    if native is None:
        test.assertIsNone(read, path)
    elif isinstance(native, pp.Some):
        test.assertIsInstance(read, pp.Some, path)
        check_read(test, native.value, read.value, f"{path}.value")
    elif isinstance(native, pp.Variant):
        test.assertIsInstance(read, pp.VariantRef, path)
        check_case(test, native, read, path)
    elif isinstance(native, pp.Struct | pp.Message):
        test.assertIsInstance(read, pp.Ref, path)
        check_fields(test, native, read, path)
    elif isinstance(native, bytes):
        test.assertIsInstance(read, memoryview, path)
        test.assertTrue(read.readonly, path)
        test.assertEqual(bytes(read), native, path)
    elif isinstance(native, tuple):
        check_list(test, native, read, path)
    elif isinstance(native, frozenset):
        test.assertIsInstance(read, pp.SetRef, path)
        test.assertEqual(len(read), len(native), path)
        for element in native:
            test.assertIn(element, read, path)
        test.assertEqual(read, native, path)
    elif isinstance(native, pp.FrozenMap):
        test.assertIsInstance(read, pp.MapRef, path)
        test.assertEqual(len(read), len(native), path)
        test.assertEqual(len(list(read)), len(native), path)
        for key, value in native.items():
            test.assertIn(key, read, path)
            check_read(test, value, read[key], f"{path}[{key!r}]")
    elif isinstance(native, float) and math.isnan(native):
        test.assertTrue(math.isnan(read), path)
    else:
        test.assertIs(type(read), type(native), path)
        test.assertEqual(read, native, path)


def check_list(
    test: unittest.TestCase, native: tuple[Any, ...], read: Any, path: str
) -> None:
    """Checks the list or the array a form `read` is the `native` tuple."""
    test.assertIsInstance(read, pp.ListRef | pp.BitsRef, path)
    test.assertEqual(len(read), len(native), path)
    for index, element in enumerate(native):
        check_read(test, element, read[index], f"{path}[{index}]")
    for index, element in enumerate(read):
        check_read(test, native[index], element, f"{path}[{index}]")
    if native:
        check_read(test, native[-1], read[-1], f"{path}[-1]")
        test.assertEqual(len(read[1:]), len(native) - 1, path)
    with test.assertRaises(IndexError):
        read[len(native)]


def check_fields(test: unittest.TestCase, native: Any, read: Any, path: str) -> None:
    """Checks each field a form `read` is the field of the `native` struct or message."""
    for field in dataclasses.fields(native):
        if field.name == "unknown_fields":
            test.assertEqual(read.unknown_fields, native.unknown_fields, path)
        else:
            value: Any = getattr(read, field.name)
            check_read(test, getattr(native, field.name), value, f"{path}.{field.name}")


def variant_class(case: pp.Variant) -> type[Any]:
    """Gets the class of the variant of the `case`."""
    for cls in type(case).__mro__:
        if pp.Variant in cls.__bases__:
            return cls
    raise TypeError(case)


def case_method(case: pp.Variant, prefix: str) -> str | None:
    """Gets the name of the method of the `case` with the `prefix`, or `None` for an unknown case.

    - A case named like the unrecognized case or a form has a trailing `_`.
    """
    if hasattr(case, "tag"):
        return None
    name: str = type(case).__name__.removeprefix(variant_class(case).__name__)
    return prefix + re.sub(r"(?<!^)(?=[A-Z])", "_", name.rstrip("_")).lower()


def check_case(
    test: unittest.TestCase, native: pp.Variant, read: Any, path: str
) -> None:
    """Checks the case a form `read` is the `native` case, and only its getter gets its value."""
    data: bytes = pp.encode(type(native), native)
    test.assertEqual(read.tag, int.from_bytes(data[:2], "little"), path)
    getter: str | None = case_method(native, "as_")
    case: Any = native
    if getter is None:
        test.assertEqual(bytes(read.value), case.value, path)
    elif hasattr(case, "value"):
        native_value: Any = case.value
        check_read(test, native_value, read.value, f"{path}.value")
        annotation: str = type(native).__annotations__["value"]
        if "None" in annotation:
            native_value = pp.Some(native_value)
        check_read(test, native_value, getattr(read, getter)(), f"{path}.{getter}()")
    else:
        test.assertIsNone(read.value, path)
    for name in dir(type(read)):
        if name.startswith("as_") and name != getter:
            test.assertIsNone(getattr(read, name)(), f"{path}.{name}()")


def builder(value: Any) -> Any:
    """Gets a builder of the `value`: an object with its fields, and mapped lists, sets and maps.

    - The elements of a set and the keys of a map are native values, which sort.
    """
    if isinstance(value, pp.Some):
        return pp.Some(builder(value.value))
    if isinstance(value, pp.Variant):
        if hasattr(value, "value") and not hasattr(value, "tag"):
            case: Any = value
            return dataclasses.replace(case, value=builder(case.value))
        return value
    if isinstance(value, pp.Struct | pp.Message):
        record: Any = value
        fields: dict[str, Any] = {
            field.name: builder(getattr(value, field.name))
            for field in dataclasses.fields(record)
            if field.name != "unknown_fields"
        }
        if isinstance(value, pp.Message) and value.unknown_fields:
            fields["unknown_fields"] = value.unknown_fields
        return types.SimpleNamespace(**fields)
    if isinstance(value, tuple):
        return pp.MappedList(list(value), builder)
    if isinstance(value, frozenset):
        return pp.MappedSet(list(value), same)
    if isinstance(value, pp.FrozenMap):
        return pp.MappedMap(list(value.items()), builder_entry)
    return value


def same(value: Any) -> Any:
    """Gets the `value`."""
    return value


def builder_entry(entry: tuple[Any, Any]) -> tuple[Any, Any]:
    """Gets the key and the builder of the value of the map `entry`."""
    return entry[0], builder(entry[1])


def message_builder(cls: type[Any], **fields: Any) -> Any:
    """Gets a builder of a message of the `cls` with the `fields`, and the others absent."""
    absent: dict[str, Any] = {
        field.name: None
        for field in dataclasses.fields(cls)
        if field.name != "unknown_fields"
    }
    return types.SimpleNamespace(**(absent | fields))
