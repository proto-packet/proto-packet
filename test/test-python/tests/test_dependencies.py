"""Tests the types of a project with the types of its dependencies."""

from __future__ import annotations

import asyncio
import dataclasses
import unittest

import proto_packet as pp
from proto_packet_test_cards.deck import Card, Deck, Shuffler, ShufflerService
from proto_packet_test_core.money import (
    Amount,
    Bill,
    Currency,
    Payment,
    PaymentCash,
    PaymentLater,
)
from proto_packet_test_core.shapes import Point, Stride, Trail, Tree
from proto_packet_test_game.table import (
    CasinoClient,
    Chain,
    ChainRef,
    Dealer,
    DealerClient,
    DealerService,
    Move,
    MoveBuf,
    MoveLeave,
    MovePay,
    MovePlay,
    MoveRef,
    Round,
    RoundBuf,
    RoundRef,
    Seat,
    SeatBuf,
    SeatMut,
    SeatRef,
    Stake,
    Table,
    TableBuf,
    TableRef,
)


def dollars(units: int) -> Amount:
    """Creates an amount of dollars."""
    return Amount(units, Currency.DOLLAR)


def bill(units: int) -> Bill:
    """Creates a bill of the `units`."""
    return Bill(amount=dollars(units), note=f"bill {units}")


def make_seat() -> Seat:
    """Creates a seat with every field."""
    return Seat(
        place=Point(1, 2),
        path=(Point(3, 4), Point(5, 6)),
        tip=dollars(7),
        currency=Currency.EURO,
        hand=(Card(8, dollars(9)),),
    )


def make_table() -> Table:
    """Creates a table with every field."""
    return Table(
        seats=(make_seat(), make_seat()),
        deck=Deck(
            cards=(Card(1, dollars(2)),),
            prices=pp.FrozenMap({Currency.DOLLAR: dollars(3)}),
        ),
        bills=(bill(2), bill(1)),
        payments=pp.FrozenMap(
            {
                Currency.DOLLAR: PaymentCash(dollars(4)),
                Currency.EURO: PaymentLater(),
            }
        ),
        paid=frozenset((bill(3), bill(4))),
        tree=Tree(Point(1, 1), (Tree(Point(2, 2), ()),)),
        boxed=Card(5, dollars(6)),
    )


class TestDealer(Dealer[None]):
    """The dealer of the tests."""

    async def deal(self, context: None, request: Deck) -> Card:
        assert request.cards is not None
        return request.cards[0]

    async def pay(self, context: None, request: Bill) -> Payment:
        assert request.amount is not None
        return PaymentCash(request.amount)


class TestShuffler(Shuffler[None]):
    """The shuffler of the tests, which leaves a deck as it is."""

    async def shuffle(self, context: None, request: Deck) -> Deck:
        return request


class TestDependencies(unittest.TestCase):
    """Tests cross-project dependencies in Python."""

    def test_structs(self) -> None:
        seat: Seat = make_seat()
        data: bytes = seat.encode()
        expected: bytes = bytes(
            [
                1,
                0,
                0,
                0,
                2,
                0,
                0,
                0,
                7,
                0,
                0,
                0,
                1,
                0,
                2,
                0,
                1,
                20,
                0,
                0,
                0,
                3,
                0,
                0,
                0,
                4,
                0,
                0,
                0,
                5,
                0,
                0,
                0,
                6,
                0,
                0,
                0,
                8,
                9,
                0,
                0,
                0,
                1,
                0,
            ]
        )
        self.assertEqual(data, expected)
        self.assertEqual(Seat.decode(data), seat)
        self.assertEqual(SeatRef(data).decode(), seat)
        self.assertEqual(SeatBuf(seat).encode(), data)
        self.assertEqual(Seat.from_json(seat.to_json()), seat)

    def test_optionals(self) -> None:
        steps: tuple[Stride, ...] = (Stride(1), Stride(2))
        empty = Round(stake=None, steps=steps, currency=None, payment=None)
        full = Round(
            stake=Stake(dollars(3)),
            steps=steps,
            currency=Currency.EURO,
            payment=PaymentLater(),
        )
        empty_bytes: bytes = bytes([0, 0, 0, 0, 0, 0, 1, 2, 0, 0, 0])
        full_bytes: bytes = bytes([3, 0, 0, 0, 1, 0, 1, 2, 2, 0, 1, 2, 0])
        for value, expected in [(empty, empty_bytes), (full, full_bytes)]:
            self.assertEqual(value.encode(), expected)
            self.assertEqual(Round.decode(expected), value)
            self.assertEqual(RoundRef(expected).decode(), value)
            self.assertEqual(RoundBuf(value).encode(), expected)
            self.assertEqual(Round.from_json(value.to_json()), value)

    def test_messages(self) -> None:
        for table in [Table(), make_table()]:
            data: bytes = table.encode()
            self.assertEqual(Table.decode(data), table)
            self.assertEqual(TableRef(data).decode(), table)
            self.assertEqual(TableBuf(table).encode(), data)
            self.assertEqual(Table.from_json(table.to_json()), table)

    def test_variants(self) -> None:
        moves: list[Move] = [
            MovePlay(Card(1, dollars(2))),
            MovePay(PaymentCash(dollars(3))),
            MovePay(PaymentLater()),
            MoveLeave(),
        ]
        for move in moves:
            data: bytes = move.encode()
            self.assertEqual(Move.decode(data), move)
            self.assertEqual(MoveRef(data).decode(), move)
            self.assertEqual(MoveBuf(move).encode(), data)
            self.assertEqual(Move.from_json(move.to_json()), move)

    def test_edits_in_place(self) -> None:
        raw: bytearray = bytearray(make_seat().encode())
        mut = SeatMut(raw)
        mut.place = Point(10, 20)
        mut.currency = Currency.DOLLAR
        mut.tip = None
        expected: Seat = dataclasses.replace(
            make_seat(), place=Point(10, 20), currency=Currency.DOLLAR, tip=None
        )
        self.assertEqual(Seat.decode(bytes(raw)), expected)

    def test_invalid_bytes(self) -> None:
        tip: bytearray = bytearray(make_seat().encode())
        tip[12] = 0
        with self.assertRaises(pp.DecodeError):
            Seat.decode(bytes(tip))
        with self.assertRaises(pp.DecodeError):
            SeatRef(bytes(tip))

        hand: bytearray = bytearray(make_seat().encode())
        hand[-2] = 0
        with self.assertRaises(pp.DecodeError):
            Seat.decode(bytes(hand))
        with self.assertRaises(pp.DecodeError):
            SeatRef(bytes(hand))

    def test_empty_list_at_last_level(self) -> None:
        def make_chain(count: int, last: Chain) -> Chain:
            value: Chain = last
            for _ in range(1, count):
                value = Chain(next=value, trail=None)
            return value

        ok_chain: Chain = make_chain(
            pp.MAX_NESTED_LEVELS - 1, Chain(next=None, trail=Trail(points=()))
        )
        data: bytes = ok_chain.encode()
        self.assertEqual(Chain.decode(data), ok_chain)
        self.assertEqual(ChainRef(data).decode(), ok_chain)
        self.assertEqual(Chain.from_json(ok_chain.to_json()), ok_chain)

        too_deep_element: Chain = make_chain(
            pp.MAX_NESTED_LEVELS - 1,
            Chain(next=None, trail=Trail(points=(Point(1, 2),))),
        )
        with self.assertRaises(pp.EncodeError) as err:
            too_deep_element.encode()
        self.assertEqual(err.exception.reason, pp.Reason.NESTED_TOO_DEEP)

        too_deep_trail: Chain = make_chain(
            pp.MAX_NESTED_LEVELS, Chain(next=None, trail=Trail(points=()))
        )
        with self.assertRaises(pp.EncodeError) as err:
            too_deep_trail.encode()
        self.assertEqual(err.exception.reason, pp.Reason.NESTED_TOO_DEEP)

    def test_sub_services(self) -> None:
        casino = CasinoClient(pp.LocalTransport(DealerService(TestDealer()), None))
        self.assertEqual(
            asyncio.run(casino.dealer.pay(bill(5))), PaymentCash(dollars(5))
        )

        # a sub-service of a dependency
        casino = CasinoClient(pp.LocalTransport(ShufflerService(TestShuffler()), None))
        deck = Deck(cards=(Card(1, dollars(2)),))
        self.assertEqual(asyncio.run(casino.shuffler.shuffle(deck)), deck)

    def test_services(self) -> None:
        service = DealerService(TestDealer())
        for fmt in pp.Format:
            transport = pp.LocalTransport(service, None, format=fmt)
            client = DealerClient(transport)
            card = Card(1, dollars(2))
            self.assertEqual(asyncio.run(client.deal(Deck(cards=(card,)))), card)
            self.assertEqual(asyncio.run(client.pay(bill(5))), PaymentCash(dollars(5)))
