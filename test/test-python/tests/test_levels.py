"""The levels: a value nests at most 64 structs, messages and variants."""

from __future__ import annotations

import dataclasses
import unittest

import proto_packet as pp

from proto_packet_test import boxing
from proto_packet_test.levels import messages, structs, variants
from tests.support import le16, le32

BRANCH: bytes = bytes(23) + b"\x10" + le32(8) + le32(8)
"""The bytes of a branch without fields before the next branch it holds."""

VINE: bytes = le16(0) + (1 << 4).to_bytes(8, "little")
"""The bytes of a vine without fields before the next vine it holds."""

FRUIT: bytes = le16(5)
"""The bytes of a fruit before the next fruit it holds."""


def node(count: int) -> boxing.Node:
    """Creates a list of `count` nodes, each holding the next."""
    value = boxing.Node(0, None)
    for _ in range(1, count):
        value = boxing.Node(0, value)
    return value


def vine(count: int) -> messages.Vine:
    """Creates `count` vines, each holding the next."""
    return vines(count, messages.Vine())


def fruit(count: int) -> variants.Fruit:
    """Creates `count` fruits, each holding the next, and the last a seed."""
    return fruits(count, variants.FruitSeed(0))


def branches(count: int, last: structs.Branch) -> structs.Branch:
    """Creates `count` branches, each holding the next, where the last is the `last`."""
    value: structs.Branch = last
    for _ in range(1, count):
        value = structs.Branch(None, None, None, None, (), pp.FrozenMap(), value)
    return value


def vines(count: int, last: messages.Vine) -> messages.Vine:
    """Creates `count` vines, each holding the next, where the last is the `last`."""
    value: messages.Vine = last
    for _ in range(1, count):
        value = messages.Vine(next=value)
    return value


def fruits(count: int, last: variants.Fruit) -> variants.Fruit:
    """Creates `count` fruits, each holding the next, where the last is the `last`."""
    value: variants.Fruit = last
    for _ in range(1, count):
        value = variants.FruitInner(value)
    return value


class TestLevels(unittest.TestCase):
    """The levels."""

    def check_levels(
        self, cls: type[pp.Packet], value: pp.Packet, data: bytes, is_valid: bool
    ) -> None:
        """Checks the `value` and its `data` are written and read if `is_valid`, and neither if not."""
        if is_valid:
            self.assertEqual(value.encode(), data)
            self.assertEqual(cls.decode(data), value)
            self.assertEqual(cls.from_json(value.to_json()), value)
            return
        with self.assertRaises(pp.EncodeError) as encode:
            value.encode()
        self.assertEqual(encode.exception.reason, pp.Reason.NESTED_TOO_DEEP)
        with self.assertRaises(pp.DecodeError) as decode:
            cls.decode(data)
        self.assertEqual(decode.exception.reason, pp.Reason.NESTED_TOO_DEEP)
        with self.assertRaises(pp.JsonError):
            cls.from_json(value.to_json())

    def test_most_levels(self) -> None:
        """A value of 64 levels is written and read, and one of 65 isn't."""
        for make in [node, vine, fruit]:
            with self.subTest(make.__name__):
                most: pp.Packet = make(pp.MAX_NESTED_LEVELS)
                cls: type[pp.Packet] = type(most)
                self.assertEqual(cls.decode(most.encode()), most)
                self.assertEqual(cls.from_json(most.to_json()), most)
                deep: pp.Packet = make(pp.MAX_NESTED_LEVELS + 1)
                with self.assertRaises(pp.EncodeError) as context:
                    deep.encode()
                self.assertEqual(context.exception.reason, pp.Reason.NESTED_TOO_DEEP)
                with self.assertRaises(pp.JsonError):
                    cls.from_json(deep.to_json())

    def test_decode_levels(self) -> None:
        """Bytes of 65 levels aren't read."""
        data: bytes = FRUIT * 64 + bytes.fromhex("010000000000")
        with self.assertRaises(pp.DecodeError) as context:
            variants.Fruit.decode(data)
        self.assertEqual(context.exception.reason, pp.Reason.NESTED_TOO_DEEP)
        self.assertEqual(variants.Fruit.decode(data[2:]), fruit(64))

    def test_fields_of_a_struct_that_holds_itself(self) -> None:
        """A field of a struct that counts its levels is a level below it, whatever its type."""
        leaf = structs.Leaf(7)
        bare = structs.Bud(None)
        full = structs.Bud(leaf)
        empty = structs.Branch(None, None, None, None, (), pp.FrozenMap(), None)
        replace = dataclasses.replace
        test_cases: list[tuple[str, structs.Branch, int]] = [
            ("no fields", empty, 1),
            ("a leaf", replace(empty, leaf=leaf), 2),
            ("a twig", replace(empty, twig=structs.Twig(leaf)), 3),
            ("a bud", replace(empty, bud=bare), 2),
            ("a bud with a leaf", replace(empty, bud=full), 3),
            ("an array", replace(empty, pair=(bare, bare)), 2),
            ("an array with a leaf", replace(empty, pair=(bare, full)), 3),
            ("a list", replace(empty, buds=(bare, bare)), 2),
            ("a list with a leaf", replace(empty, buds=(bare, bare, full)), 3),
            ("a map", replace(empty, labels=pp.FrozenMap({1: bare, 2: bare})), 2),
            (
                "a map with a leaf",
                replace(empty, labels=pp.FrozenMap({1: full, 2: bare})),
                3,
            ),
        ]
        for name, last, levels in test_cases:
            with self.subTest(name):
                count: int = pp.MAX_NESTED_LEVELS + 1 - levels
                for links, is_valid in [(count, True), (count + 1, False)]:
                    value: structs.Branch = branches(links, last)
                    data: bytes = BRANCH * (links - 1) + last.encode()
                    self.check_levels(structs.Branch, value, data, is_valid)

    def test_fields_of_a_message_that_holds_itself(self) -> None:
        """A field of a message that counts its levels is a level below it, whatever its type."""
        leaf = structs.Leaf(7)
        bare = structs.Bud(None)
        full = structs.Bud(leaf)
        unknown = messages.Vine.decode(
            le16(0) + (1 << 8).to_bytes(8, "little") + bytes(15)
        )
        test_cases: list[tuple[str, messages.Vine, int]] = [
            ("no fields", messages.Vine(), 1),
            ("a number", messages.Vine(length=1), 1),
            ("a leaf", messages.Vine(leaf=leaf), 2),
            ("a bud", messages.Vine(bud=bare), 2),
            ("a bud with a leaf", messages.Vine(bud=full), 3),
            ("a list without elements", messages.Vine(buds=()), 1),
            ("a list", messages.Vine(buds=(bare, bare)), 2),
            ("a list with a leaf", messages.Vine(buds=(bare, full)), 3),
            ("a field it doesn't know", unknown, 1),
        ]
        for name, last, levels in test_cases:
            with self.subTest(name):
                count: int = pp.MAX_NESTED_LEVELS + 1 - levels
                for links, is_valid in [(count, True), (count + 1, False)]:
                    value: messages.Vine = vines(links, last)
                    data: bytes = VINE * (links - 1) + last.encode()
                    self.check_levels(messages.Vine, value, data, is_valid)

    def test_cases_of_a_variant_that_holds_itself(self) -> None:
        """A case of a variant that counts its levels is a level below it, whatever its type."""
        leaf = structs.Leaf(7)
        bare = structs.Bud(None)
        full = structs.Bud(leaf)
        unknown = variants.Fruit.decode(le16(9) + bytes(15))
        test_cases: list[tuple[str, variants.Fruit, int]] = [
            ("a number", variants.FruitSeed(1), 1),
            ("a leaf", variants.FruitLeaf(leaf), 2),
            ("a bud", variants.FruitBud(bare), 2),
            ("a bud with a leaf", variants.FruitBud(full), 3),
            ("a list without elements", variants.FruitBuds(()), 1),
            ("a list", variants.FruitBuds((bare, bare)), 2),
            ("a list with a leaf", variants.FruitBuds((full, bare)), 3),
            ("a case it doesn't know", unknown, 1),
        ]
        for name, last, levels in test_cases:
            with self.subTest(name):
                count: int = pp.MAX_NESTED_LEVELS + 1 - levels
                for links, is_valid in [(count, True), (count + 1, False)]:
                    value: variants.Fruit = fruits(links, last)
                    data: bytes = FRUIT * (links - 1) + last.encode()
                    self.check_levels(variants.Fruit, value, data, is_valid)
