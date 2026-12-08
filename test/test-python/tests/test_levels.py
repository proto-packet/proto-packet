"""The levels: a value nests at most 64 structs, messages & variants."""

from __future__ import annotations

import unittest

import proto_packet as pp

from proto_packet_test import boxing
from proto_packet_test.levels import messages, variants


def node(count: int) -> boxing.Node:
    """Creates a list of `count` nodes, each holding the next."""
    value = boxing.Node(0, None)
    for _ in range(1, count):
        value = boxing.Node(0, value)
    return value


def vine(count: int) -> messages.Vine:
    """Creates `count` vines, each holding the next."""
    value = messages.Vine()
    for _ in range(1, count):
        value = messages.Vine(next=value)
    return value


def fruit(count: int) -> variants.Fruit:
    """Creates `count` fruits, each holding the next, & the last a seed."""
    value: variants.Fruit = variants.FruitSeed(0)
    for _ in range(1, count):
        value = variants.FruitInner(value)
    return value


class TestLevels(unittest.TestCase):
    """The levels."""

    def test_most_levels(self) -> None:
        """A value of 64 levels is written & read, & one of 65 isn't."""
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
        data: bytes = bytes.fromhex("0500") * 64 + bytes.fromhex("010000000000")
        with self.assertRaises(pp.DecodeError) as context:
            variants.Fruit.decode(data)
        self.assertEqual(context.exception.reason, pp.Reason.NESTED_TOO_DEEP)
        self.assertEqual(variants.Fruit.decode(data[2:]), fruit(64))
