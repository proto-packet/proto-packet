package io.github.protopacket.test.game

import io.github.protopacket.DecodeException
import io.github.protopacket.service.Format
import io.github.protopacket.service.LocalTransport
import io.github.protopacket.test.cards.deck.Card
import io.github.protopacket.test.cards.deck.Deck
import io.github.protopacket.test.cards.deck.Shuffler
import io.github.protopacket.test.cards.deck.ShufflerService
import io.github.protopacket.test.core.money.Amount
import io.github.protopacket.test.core.money.Bill
import io.github.protopacket.test.core.money.BillBuilder
import io.github.protopacket.test.core.money.Currency
import io.github.protopacket.test.core.money.Payment
import io.github.protopacket.test.core.shapes.Point
import io.github.protopacket.test.core.shapes.Stride
import io.github.protopacket.test.core.shapes.Tree
import io.github.protopacket.test.game.table.CasinoClient
import io.github.protopacket.test.game.table.Dealer
import io.github.protopacket.test.game.table.DealerClient
import io.github.protopacket.test.game.table.DealerService
import io.github.protopacket.test.game.table.Move
import io.github.protopacket.test.game.table.MoveBuf
import io.github.protopacket.test.game.table.MoveRef
import io.github.protopacket.test.game.table.Round
import io.github.protopacket.test.game.table.RoundBuf
import io.github.protopacket.test.game.table.RoundBuilder
import io.github.protopacket.test.game.table.RoundRef
import io.github.protopacket.test.game.table.Seat
import io.github.protopacket.test.game.table.SeatBuf
import io.github.protopacket.test.game.table.SeatBuilder
import io.github.protopacket.test.game.table.SeatMut
import io.github.protopacket.test.game.table.SeatRef
import io.github.protopacket.test.game.table.Stake
import io.github.protopacket.test.game.table.Table
import io.github.protopacket.test.game.table.TableBuf
import io.github.protopacket.test.game.table.TableBuilder
import io.github.protopacket.test.game.table.TableRef
import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Test

/** Tests the types of a project with the types of its dependencies. */
class LinkedTest {

    private fun dollars(units: Int): Amount = Amount(units, Currency.DOLLAR)

    private fun bill(units: Int): Bill = Bill(amount = dollars(units), note = "bill $units")

    private fun seat(): Seat =
        Seat(
            place = Point(1, 2),
            path = listOf(Point(3, 4), Point(5, 6)),
            tip = dollars(7),
            currency = Currency.EURO,
            hand = listOf(Card(8.toByte(), dollars(9))),
        )

    private fun table(): Table =
        Table(
            seats = listOf(seat(), seat()),
            deck =
                Deck(
                    cards = listOf(Card(1.toByte(), dollars(2))),
                    prices = mapOf(Currency.DOLLAR to dollars(3)),
                ),
            bills = listOf(bill(2), bill(1)),
            payments =
                mapOf(
                    Currency.DOLLAR to Payment.Cash(dollars(4)),
                    Currency.EURO to Payment.Later,
                ),
            paid = setOf(bill(3), bill(4)),
            tree = Tree(Point(1, 1), listOf(Tree(Point(2, 2), emptyList()))),
            boxed = Card(5.toByte(), dollars(6)),
        )

    @Test
    fun structs() {
        val seat: Seat = seat()
        val bytes: ByteArray = seat.encode()
        val expected =
            byteArrayOf(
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
            )
        assertArrayEquals(expected, bytes)
        assertEquals(seat, Seat.decode(bytes))
        assertEquals(seat, SeatRef.of(bytes).decode())
        assertArrayEquals(bytes, SeatBuf.from(seat).encode())
        assertEquals(seat, Seat.fromJson(seat.toJson()))
    }

    @Test
    fun optionals() {
        val steps: List<Stride> = listOf(Stride(1.toByte()), Stride(2.toByte()))
        val empty = Round(steps = steps)
        val full =
            Round(
                stake = Stake(dollars(3)),
                steps = steps,
                currency = Currency.EURO,
                payment = Payment.Later,
            )
        val emptyBytes = byteArrayOf(0, 0, 0, 0, 0, 0, 1, 2, 0, 0, 0)
        val fullBytes = byteArrayOf(3, 0, 0, 0, 1, 0, 1, 2, 2, 0, 1, 2, 0)
        for ((round, bytes) in listOf(empty to emptyBytes, full to fullBytes)) {
            assertArrayEquals(bytes, round.encode())
            assertEquals(round, Round.decode(bytes))
            assertEquals(round, RoundRef.of(bytes).decode())
            assertArrayEquals(bytes, RoundBuf.from(round).encode())
            assertEquals(round, Round.fromJson(round.toJson()))
        }
        assertArrayEquals(emptyBytes, RoundBuilder(steps = steps).encode())
    }

    @Test
    fun messages() {
        for (table in listOf(Table(), table())) {
            val bytes: ByteArray = table.encode()
            assertEquals(table, Table.decode(bytes))
            assertEquals(table, TableRef.of(bytes).decode())
            assertArrayEquals(bytes, TableBuf.from(table).encode())
            assertEquals(table, Table.fromJson(table.toJson()))
        }
    }

    @Test
    fun variants() {
        val moves: List<Move> =
            listOf(
                Move.Play(Card(1.toByte(), dollars(2))),
                Move.Pay(Payment.Cash(dollars(3))),
                Move.Pay(Payment.Later),
                Move.Leave,
            )
        for (move in moves) {
            val bytes: ByteArray = move.encode()
            assertEquals(move, Move.decode(bytes))
            assertEquals(move, MoveRef.of(bytes).decode())
            assertArrayEquals(bytes, MoveBuf.from(move).encode())
            assertEquals(move, Move.fromJson(move.toJson()))
        }
    }

    @Test
    fun builders() {
        val seat: Seat = seat()
        val builder =
            SeatBuilder(
                place = seat.place,
                path = seat.path,
                tip = dollars(7),
                currency = seat.currency,
                hand = seat.hand,
            )
        assertArrayEquals(seat.encode(), builder.encode())

        val bill = BillBuilder(amount = dollars(1), note = "bill 1")
        val bytes: ByteArray = TableBuilder(bills = listOf(bill)).encode()
        assertEquals(Table(bills = listOf(bill(1))), Table.decode(bytes))
    }

    @Test
    fun editsInPlace() {
        val bytes: ByteArray = seat().encode()
        val mut: SeatMut = SeatMut.of(bytes)
        mut.setPlace(Point(10, 20))
        mut.setCurrency(Currency.DOLLAR)
        mut.setTip(null)
        val expected: Seat =
            seat().copy(place = Point(10, 20), currency = Currency.DOLLAR, tip = null)
        assertEquals(expected, Seat.decode(bytes))
    }

    @Test
    fun invalidBytes() {
        // the currency of the tip is zero, which a dependency checks
        val tip: ByteArray = seat().encode()
        tip[12] = 0
        assertThrows(DecodeException::class.java) { Seat.decode(tip) }
        assertThrows(DecodeException::class.java) { SeatRef.of(tip) }

        // the currency of the card in the hand is zero, which a dependency of a dependency checks
        val hand: ByteArray = seat().encode()
        hand[hand.size - 2] = 0
        assertThrows(DecodeException::class.java) { Seat.decode(hand) }
        assertThrows(DecodeException::class.java) { SeatRef.of(hand) }
    }

    /** The dealer of the tests. */
    private class TestDealer : Dealer<Void?> {

        override fun deal(context: Void?, request: Deck): Card = request.cards!!.first()

        override fun pay(context: Void?, request: Bill): Payment = Payment.Cash(request.amount!!)
    }

    /** The shuffler of the tests, which leaves a deck as it is. */
    private class TestShuffler : Shuffler<Void?> {

        override fun shuffle(context: Void?, request: Deck): Deck = request
    }

    @Test
    fun subServices() {
        val dealer = LocalTransport(DealerService(TestDealer()), null)
        assertEquals(Payment.Cash(dollars(5)), CasinoClient(dealer).dealer().pay(bill(5)))

        // a sub-service of a dependency
        val shuffler = LocalTransport(ShufflerService(TestShuffler()), null)
        val deck = Deck(cards = listOf(Card(1.toByte(), dollars(2))))
        assertEquals(deck, CasinoClient(shuffler).shuffler().shuffle(deck))
    }

    @Test
    fun services() {
        val transport: LocalTransport<Void?> = LocalTransport(DealerService(TestDealer()), null)
        for (format in Format.entries) {
            val client = DealerClient(transport.withFormat(format))
            val card = Card(1.toByte(), dollars(2))
            assertEquals(card, client.deal(Deck(cards = listOf(card))))
            assertEquals(Payment.Cash(dollars(5)), client.pay(bill(5)))
        }
    }
}
