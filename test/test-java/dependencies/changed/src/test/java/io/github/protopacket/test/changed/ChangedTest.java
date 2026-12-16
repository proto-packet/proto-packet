package io.github.protopacket.test.changed;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.github.protopacket.test.cards.deck.CardRef;
import io.github.protopacket.test.core.money.Currency;
import io.github.protopacket.test.core.shapes.Point;
import io.github.protopacket.test.core.shapes.Stride;
import io.github.protopacket.test.game.table.Move;
import io.github.protopacket.test.game.table.RoundBuilder;
import io.github.protopacket.test.game.table.Seat;
import io.github.protopacket.test.game.table.SeatBuf;
import io.github.protopacket.test.game.table.SeatBuilder;
import io.github.protopacket.test.game.table.SeatMut;
import io.github.protopacket.test.game.table.SeatRef;

import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.function.Executable;

import java.util.List;

/** Tests that a struct isn't used with a dependency from another version of its schema. */
class ChangedTest {

    /**
     * Checks that the code doesn't run, since the amount is of another version.
     *
     * <p>A class that didn't load before has its first error as the cause of any other. The name in
     * the error has the mod that the project of the class mounts the dependency on.
     */
    private static void assertChanged(Executable code) {
        Throwable error = assertThrows(LinkageError.class, code);
        while (error.getCause() != null) {
            error = error.getCause();
        }
        String message = "money.Amount` is from another version of its schema";
        assertTrue(error.getMessage().contains(message), error.toString());
    }

    @Test
    void structs() {
        Point place = new Point(1, 2);
        assertChanged(() -> new Seat(place, List.of(), Currency.EURO, List.of()).encode());
        assertChanged(() -> new SeatBuilder(place, List.of(), Currency.EURO, List.of()).encode());
    }

    @Test
    void heldByAnotherStruct() {
        // the absent stake isn't loaded, but the zeros in its place are as long as an amount
        assertChanged(() -> new RoundBuilder(List.of(new Stride((byte) 1))).encode());
    }

    @Test
    void bytes() {
        byte[] seat = new byte[23];
        assertChanged(() -> Seat.decode(seat));
        assertChanged(() -> SeatRef.of(seat));
        assertChanged(() -> SeatBuf.of(seat));
        assertChanged(() -> SeatMut.of(seat));
        assertChanged(() -> CardRef.of(new byte[7]));
    }

    @Test
    void variants() throws Exception {
        // a variant has no offsets, so its other cases still work
        Move move = new Move.Leave();
        assertEquals(move, Move.decode(move.encode()));
    }
}
