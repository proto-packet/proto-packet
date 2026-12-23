package io.github.protopacket.test.game;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import io.github.protopacket.DecodeException;
import io.github.protopacket.service.Format;
import io.github.protopacket.service.LocalTransport;
import io.github.protopacket.test.cards.deck.Card;
import io.github.protopacket.test.cards.deck.Deck;
import io.github.protopacket.test.cards.deck.Shuffler;
import io.github.protopacket.test.cards.deck.ShufflerService;
import io.github.protopacket.test.core.money.Amount;
import io.github.protopacket.test.core.money.Bill;
import io.github.protopacket.test.core.money.BillBuilder;
import io.github.protopacket.test.core.money.Currency;
import io.github.protopacket.test.core.money.Payment;
import io.github.protopacket.test.core.shapes.Point;
import io.github.protopacket.test.core.shapes.Stride;
import io.github.protopacket.test.core.shapes.Tree;
import io.github.protopacket.test.game.table.CasinoClient;
import io.github.protopacket.test.game.table.Dealer;
import io.github.protopacket.test.game.table.DealerClient;
import io.github.protopacket.test.game.table.DealerService;
import io.github.protopacket.test.game.table.Move;
import io.github.protopacket.test.game.table.MoveBuf;
import io.github.protopacket.test.game.table.MoveRef;
import io.github.protopacket.test.game.table.Round;
import io.github.protopacket.test.game.table.RoundBuf;
import io.github.protopacket.test.game.table.RoundBuilder;
import io.github.protopacket.test.game.table.RoundRef;
import io.github.protopacket.test.game.table.Seat;
import io.github.protopacket.test.game.table.SeatBuf;
import io.github.protopacket.test.game.table.SeatBuilder;
import io.github.protopacket.test.game.table.SeatMut;
import io.github.protopacket.test.game.table.SeatRef;
import io.github.protopacket.test.game.table.Stake;
import io.github.protopacket.test.game.table.Table;
import io.github.protopacket.test.game.table.TableBuf;
import io.github.protopacket.test.game.table.TableBuilder;
import io.github.protopacket.test.game.table.TableRef;

import org.junit.jupiter.api.Test;

import java.util.List;
import java.util.Map;
import java.util.Set;

/** Tests the types of a project with the types of its dependencies. */
class LinkedTest {

    /** Creates an amount of dollars. */
    private static Amount dollars(int units) {
        return new Amount(units, Currency.DOLLAR);
    }

    /** Creates a bill of the {@code units}. */
    private static Bill bill(int units) {
        return new Bill().withAmount(dollars(units)).withNote("bill " + units);
    }

    /** Creates a seat with every field. */
    private static Seat seat() {
        return new Seat(
                        new Point(1, 2),
                        List.of(new Point(3, 4), new Point(5, 6)),
                        Currency.EURO,
                        List.of(new Card((byte) 8, dollars(9))))
                .withTip(dollars(7));
    }

    /** Creates a table with every field. */
    private static Table table() {
        return new Table()
                .withSeats(List.of(seat(), seat()))
                .withDeck(
                        new Deck()
                                .withCards(List.of(new Card((byte) 1, dollars(2))))
                                .withPrices(Map.of(Currency.DOLLAR, dollars(3))))
                .withBills(List.of(bill(2), bill(1)))
                .withPayments(
                        Map.of(
                                Currency.DOLLAR,
                                new Payment.Cash(dollars(4)),
                                Currency.EURO,
                                new Payment.Later()))
                .withPaid(Set.of(bill(3), bill(4)))
                .withTree(new Tree(new Point(1, 1), List.of(new Tree(new Point(2, 2), List.of()))))
                .withBoxed(new Card((byte) 5, dollars(6)));
    }

    @Test
    void structs() throws Exception {
        Seat seat = seat();
        byte[] expected = {
            1, 0, 0, 0, 2, 0, 0, 0, // the place
            7, 0, 0, 0, 1, 0, // the tip
            2, 0, // the currency
            1, // the presence of the tip
            20, 0, 0, 0, // the end of the path
            3, 0, 0, 0, 4, 0, 0, 0, 5, 0, 0, 0, 6, 0, 0, 0, // the path
            8, 9, 0, 0, 0, 1, 0, // the hand
        };
        assertArrayEquals(expected, seat.encode());
        assertEquals(seat, Seat.decode(expected));
        assertEquals(seat, SeatRef.of(expected).decode());
        assertArrayEquals(expected, SeatBuf.from(seat).encode());
        assertEquals(seat, Seat.fromJson(seat.toJson()));

        SeatRef ref = SeatRef.of(expected);
        assertEquals(6, ref.path().get(1).y());
        assertEquals(7, ref.tip().orElseThrow().units());
        assertEquals(Currency.DOLLAR, ref.hand().get(0).price().currency());
    }

    @Test
    void optionals() throws Exception {
        List<Stride> steps = List.of(new Stride((byte) 1), new Stride((byte) 2));
        Round empty = new Round(steps);
        Round full =
                new Round(steps)
                        .withStake(new Stake(dollars(3)))
                        .withCurrency(Currency.EURO)
                        .withPayment(new Payment.Later());
        byte[] emptyBytes = {0, 0, 0, 0, 0, 0, 1, 2, 0, 0, 0};
        byte[] fullBytes = {3, 0, 0, 0, 1, 0, 1, 2, 2, 0, 1, 2, 0};
        for (Map.Entry<Round, byte[]> entry :
                List.of(Map.entry(empty, emptyBytes), Map.entry(full, fullBytes))) {
            Round round = entry.getKey();
            byte[] bytes = entry.getValue();
            assertArrayEquals(bytes, round.encode());
            assertEquals(round, Round.decode(bytes));
            assertEquals(round, RoundRef.of(bytes).decode());
            assertArrayEquals(bytes, RoundBuf.from(round).encode());
            assertEquals(round, Round.fromJson(round.toJson()));
        }
        assertArrayEquals(emptyBytes, new RoundBuilder(steps).encode());
    }

    @Test
    void messages() throws Exception {
        for (Table table : List.of(new Table(), table())) {
            byte[] bytes = table.encode();
            assertEquals(table, Table.decode(bytes));
            assertEquals(table, TableRef.of(bytes).decode());
            assertArrayEquals(bytes, TableBuf.from(table).encode());
            assertEquals(table, Table.fromJson(table.toJson()));
        }
    }

    @Test
    void variants() throws Exception {
        List<Move> moves =
                List.of(
                        new Move.Play(new Card((byte) 1, dollars(2))),
                        new Move.Pay(new Payment.Cash(dollars(3))),
                        new Move.Pay(new Payment.Later()),
                        new Move.Leave());
        for (Move move : moves) {
            byte[] bytes = move.encode();
            assertEquals(move, Move.decode(bytes));
            assertEquals(move, MoveRef.of(bytes).decode());
            assertArrayEquals(bytes, MoveBuf.from(move).encode());
            assertEquals(move, Move.fromJson(move.toJson()));
        }
    }

    @Test
    void builders() throws Exception {
        Seat seat = seat();
        SeatBuilder builder =
                new SeatBuilder(seat.place(), seat.path(), seat.currency(), seat.hand())
                        .withTip(dollars(7));
        assertArrayEquals(seat.encode(), builder.encode());

        BillBuilder bill = new BillBuilder().withAmount(dollars(1)).withNote("bill 1");
        byte[] bytes = new TableBuilder().withBills(List.of(bill)).encode();
        assertEquals(new Table().withBills(List.of(bill(1))), Table.decode(bytes));
    }

    @Test
    void editsInPlace() throws Exception {
        byte[] bytes = seat().encode();
        SeatMut mut = SeatMut.of(bytes);
        mut.setPlace(new Point(10, 20));
        mut.setCurrency(Currency.DOLLAR);
        mut.clearTip();
        Seat expected =
                seat().withPlace(new Point(10, 20)).withCurrency(Currency.DOLLAR).withoutTip();
        assertEquals(expected, Seat.decode(bytes));
    }

    @Test
    void invalidBytes() {
        // the currency of the tip is zero, which a dependency checks
        byte[] tip = seat().encode();
        tip[12] = 0;
        assertThrows(DecodeException.class, () -> Seat.decode(tip));
        assertThrows(DecodeException.class, () -> SeatRef.of(tip));

        // the currency of the card in the hand is zero, which a dependency of a dependency checks
        byte[] hand = seat().encode();
        hand[hand.length - 2] = 0;
        assertThrows(DecodeException.class, () -> Seat.decode(hand));
        assertThrows(DecodeException.class, () -> SeatRef.of(hand));
    }

    /** The dealer of the tests. */
    private static final class TestDealer implements Dealer<Void> {

        @Override
        public Card deal(Void context, Deck request) {
            return request.cards().orElseThrow().get(0);
        }

        @Override
        public Payment pay(Void context, Bill request) {
            return new Payment.Cash(request.amount().orElseThrow());
        }
    }

    /** The shuffler of the tests, which leaves a deck as it is. */
    private static final class TestShuffler implements Shuffler<Void> {

        @Override
        public Deck shuffle(Void context, Deck request) {
            return request;
        }
    }

    @Test
    void subServices() throws Exception {
        LocalTransport<Void> dealer =
                new LocalTransport<>(new DealerService<>(new TestDealer()), null);
        assertEquals(new Payment.Cash(dollars(5)), new CasinoClient(dealer).dealer().pay(bill(5)));

        // a sub-service of a dependency
        LocalTransport<Void> shuffler =
                new LocalTransport<>(new ShufflerService<>(new TestShuffler()), null);
        Deck deck = new Deck().withCards(List.of(new Card((byte) 1, dollars(2))));
        assertEquals(deck, new CasinoClient(shuffler).shuffler().shuffle(deck));
    }

    @Test
    void services() throws Exception {
        LocalTransport<Void> transport =
                new LocalTransport<>(new DealerService<>(new TestDealer()), null);
        for (Format format : Format.values()) {
            DealerClient client = new DealerClient(transport.withFormat(format));
            Card card = new Card((byte) 1, dollars(2));
            assertEquals(card, client.deal(new Deck().withCards(List.of(card))));
            assertEquals(new Payment.Cash(dollars(5)), client.pay(bill(5)));
        }
    }
}
