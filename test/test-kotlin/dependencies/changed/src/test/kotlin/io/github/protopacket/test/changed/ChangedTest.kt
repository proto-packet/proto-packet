package io.github.protopacket.test.changed

import io.github.protopacket.test.cards.deck.CardRef
import io.github.protopacket.test.core.money.Currency
import io.github.protopacket.test.core.shapes.Point
import io.github.protopacket.test.core.shapes.Stride
import io.github.protopacket.test.game.table.Move
import io.github.protopacket.test.game.table.RoundBuilder
import io.github.protopacket.test.game.table.Seat
import io.github.protopacket.test.game.table.SeatBuf
import io.github.protopacket.test.game.table.SeatBuilder
import io.github.protopacket.test.game.table.SeatMut
import io.github.protopacket.test.game.table.SeatRef
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

/** Tests that a struct isn't used with a dependency from another version of its schema. */
class ChangedTest {

    /**
     * Checks that the code doesn't run, since the amount is of another version.
     *
     * A class that didn't load before has its first error as the cause of any other. The name in
     * the error has the mod that the project of the class mounts the dependency on.
     */
    private fun assertChanged(code: () -> Unit) {
        var error: Throwable = assertThrows(LinkageError::class.java) { code() }
        while (error.cause != null) {
            error = error.cause!!
        }
        val message = "money.Amount` is from another version of its schema"
        assertTrue(error.message?.contains(message) == true, error.toString())
    }

    @Test
    fun structs() {
        val place = Point(1u, 2u)
        assertChanged { Seat(place, emptyList(), null, Currency.EURO, emptyList()).encode() }
        assertChanged { SeatBuilder(place, emptyList(), null, Currency.EURO, emptyList()).encode() }
    }

    @Test
    fun heldByAnotherStruct() {
        // the absent stake isn't loaded, but the zeros in its place are as long as an amount
        assertChanged { RoundBuilder(steps = listOf(Stride(1.toUByte()))).encode() }
    }

    @Test
    fun bytes() {
        val seat = ByteArray(23)
        assertChanged { Seat.decode(seat) }
        assertChanged { SeatRef.of(seat) }
        assertChanged { SeatBuf.of(seat) }
        assertChanged { SeatMut.of(seat) }
        assertChanged { CardRef.of(ByteArray(7)) }
    }

    @Test
    fun variants() {
        // a variant has no offsets, so its other cases still work
        val move = Move.Leave
        assertEquals(move, Move.decode(move.encode()))
    }
}
