"""The collections: lists, arrays, sets, maps and bitsets, and the order of their elements."""

from __future__ import annotations

import unittest
import uuid

import proto_packet as pp

from proto_packet_test.structs import bitsets, keys, lists, maps, nested, sets
from proto_packet_test.structs.empty import Empty
from proto_packet_test.structs.types import SpecialTypes
from tests.support import check_codec, check_decode_error, le32

ID: uuid.UUID = uuid.UUID("00112233-4455-6677-8899-aabbccddeeff")


def set_fields(one: frozenset[int]) -> sets.SetFields:
    """Creates a set of the fields with the `one` field and every other empty."""
    return sets.SetFields(
        one,
        frozenset(),
        frozenset(),
        frozenset(),
        frozenset(),
        None,
        frozenset(),
        frozenset(),
    )


class TestCollections(unittest.TestCase):
    """The collections."""

    def test_lists(self) -> None:
        """A list of fixed-size elements is the elements, and any other list has a count and ends."""
        value = lists.ListFields(
            (1, 2),
            (True, False, True),
            ("a", ""),
            (nested.Point(1, 2),),
            (),
            (b"\x01", b""),
            None,
            (Empty(), Empty()),
        )
        decoded: lists.ListFields = lists.ListFields.decode(value.encode())
        self.assertEqual(decoded, value)
        self.assertEqual(lists.ListFields.from_json(value.to_json()), value)

    def test_plain_lists(self) -> None:
        """A struct holds a list of itself."""
        value = lists.Tree(1, (lists.Tree(2, ()), lists.Tree(3, ())))
        self.assertEqual(lists.Tree.decode(value.encode()), value)
        self.assertEqual(
            value.to_json(),
            '{"value":1,"children":[{"value":2,"children":[]},{"value":3,"children":[]}]}',
        )

    def test_array_length(self) -> None:
        """An array of the wrong length isn't written."""
        with self.assertRaises(pp.EncodeError) as context:
            maps.MapFields(
                pp.FrozenMap(),
                pp.FrozenMap(),
                pp.FrozenMap(),
                pp.FrozenMap(),
                pp.FrozenMap(),
                pp.FrozenMap({ID: (1.0,)}),
                pp.FrozenMap(),
            ).encode()
        self.assertEqual(context.exception.reason, pp.Reason.INVALID_LENGTH)

    def test_set_order(self) -> None:
        """A set is written in the order of its type, whatever order it was made in."""
        value: sets.SetFields = set_fields(frozenset([256, 1, 7]))
        data: bytes = value.encode()
        self.assertEqual(sets.SetFields.decode(data), value)
        self.assertIn(le32(1) + le32(7) + le32(256), data)
        self.assertTrue(value.to_json().startswith('{"one":[1,7,256]'))

    def test_set_errors(self) -> None:
        """A set with elements out of order or repeated isn't read."""
        data: bytes = set_fields(frozenset([1, 7])).encode()
        swapped: bytes = data.replace(le32(1) + le32(7), le32(7) + le32(1))
        check_decode_error(self, sets.SetFields, swapped, pp.Reason.INVALID_SET)
        repeated: bytes = data.replace(le32(1) + le32(7), le32(7) + le32(7))
        check_decode_error(self, sets.SetFields, repeated, pp.Reason.INVALID_SET)
        text: str = set_fields(frozenset([1])).to_json().replace("[1]", "[1,1]")
        with self.assertRaises(pp.JsonError):
            sets.SetFields.from_json(text)

    def test_maps(self) -> None:
        """A map is a JSON object when its keys are text, and a list of pairs when they aren't."""
        value = maps.MapFields(
            pp.FrozenMap({2: 20, 1: 10}),
            pp.FrozenMap({"b": "", "a": "x"}),
            pp.FrozenMap({nested.Point(1, 2): SpecialTypes(ID, "y")}),
            pp.FrozenMap({b"\x01": ("q",)}),
            pp.FrozenMap({7: pp.FrozenMap({2: False, 1: True})}),
            None,
            pp.FrozenMap({5: Empty()}),
        )
        text: str = value.to_json()
        self.assertTrue(
            text.startswith(
                '{"one":{"1":"10","2":"20"},"two":{"a":"x","b":""},"three":[['
            )
        )
        self.assertEqual(maps.MapFields.from_json(text), value)
        self.assertEqual(maps.MapFields.decode(value.encode()), value)
        self.assertEqual(value.one[1], 10)

    def test_map_errors(self) -> None:
        """A map with a repeated key isn't read."""
        for text in ['{"1":"10","1":"11"}', '{"1":"10","01":"11"}']:
            with self.subTest(text), self.assertRaises(pp.JsonError):
                maps.MapFields.from_json(
                    f'{{"one":{text},"two":{{}},"three":[],"four":[],"five":{{}},"seven":{{}}}}'
                )

    def test_key_order(self) -> None:
        """Keys are in the order of their type: signed ints by value, floats with NaN last and lists
        by their elements."""
        value = keys.KeyOrder(
            pp.FrozenMap({1: 0, -1: 0}),
            pp.FrozenMap({"b": 0, "a": 0}),
            pp.FrozenMap({float("nan"): 0, 1.0: 0, -1.0: 0}),
            pp.FrozenMap({pp.Date(1): 0, pp.Date(-1): 0}),
            pp.FrozenMap(),
            pp.FrozenMap({b"\x01": 0, b"": 0, b"\x00\x01": 0}),
            pp.FrozenMap({(2, 1): 0, (1, 2): 0}),
            pp.FrozenMap(),
            pp.FrozenMap({keys.Pair(1, 0): 0, keys.Pair(None, 9): 0}),
            pp.FrozenMap(),
        )
        text: str = value.to_json()
        self.assertIn('"signed":{"-1":0,"1":0}', text)
        self.assertIn('"floats":[[-1.0,0],[1.0,0],["NaN",0]]', text)
        self.assertIn('"lists":[["",0],["AAE=",0],["AQ==",0]]', text)
        self.assertIn('"arrays":[[[1,2],0],[[2,1],0]]', text)
        self.assertIn('"pairs":[[{"second":9},0],[{"first":1,"second":0},0]]', text)
        self.assertEqual(keys.KeyOrder.decode(value.encode()).to_json(), text)

    def test_bitsets(self) -> None:
        """A bitset is its bits and then a marker bit, and an empty one is no bytes."""
        value = bitsets.BitsetMessage(one=(True, False, True))
        check_codec(
            self,
            value,
            bytes.fromhex("00000100000000000000") + b"\x0d",
            '{"one":[true,false,true]}',
        )
        empty = bitsets.BitsetMessage(one=())
        check_codec(self, empty, bytes.fromhex("00000100000000000000"), '{"one":[]}')
        for data in [b"\x01", b"\x0d\x00", b"\x00"]:
            with self.subTest(data.hex()):
                check_decode_error(
                    self,
                    bitsets.BitsetVariant,
                    b"\x01\x00" + data,
                    pp.Reason.INVALID_BIT_PADDING,
                )
