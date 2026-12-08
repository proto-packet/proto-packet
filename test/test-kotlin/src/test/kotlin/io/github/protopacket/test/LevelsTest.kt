package io.github.protopacket.test

import io.github.protopacket.DecodeException
import io.github.protopacket.EncodeException
import io.github.protopacket.Packet
import io.github.protopacket.json.JsonException
import levels.messages.Vine
import levels.structs.Branch
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Test

/** Tests that values nest at most 64 levels. */
class LevelsTest {

    @Test
    fun structs() {
        val branch: Branch = branches(Packet.MAX_NESTED_LEVELS)
        assertEquals(branch, Branch.decode(branch.encode()))
        assertEquals(branch, Branch.fromJson(branch.toJson()))

        val deeper: Branch = branch().copy(next = branch)
        assertThrows(EncodeException::class.java) { deeper.encode() }
        val bytes: ByteArray = branch().copy(next = branches(Packet.MAX_NESTED_LEVELS - 1)).encode()
        val error: DecodeException =
            assertThrows(DecodeException::class.java) {
                Branch.decode(bytes, 0, bytes.size, Packet.MAX_NESTED_LEVELS - 1)
            }
        assertEquals(DecodeException.Reason.NESTED_TOO_DEEP, error.reason())
        assertThrows(JsonException::class.java) { Branch.fromJson(deeper.toJson()) }
    }

    @Test
    fun messages() {
        var vine = Vine()
        for (level in 1 until Packet.MAX_NESTED_LEVELS) {
            vine = Vine(next = vine)
        }
        assertEquals(vine, Vine.decode(vine.encode()))
        assertThrows(EncodeException::class.java) { Vine(next = vine).encode() }
    }

    /** Creates a branch with no buds & no labels. */
    private fun branch(): Branch = Branch(buds = listOf(), labels = mapOf())

    /** Nests the number of [levels] of branches. */
    private fun branches(levels: Int): Branch {
        var branch: Branch = branch()
        for (level in 1 until levels) {
            branch = branch().copy(next = branch)
        }
        return branch
    }
}
