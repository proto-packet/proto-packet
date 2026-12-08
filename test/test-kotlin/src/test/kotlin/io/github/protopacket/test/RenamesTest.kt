package io.github.protopacket.test

import io.github.protopacket.test.renames.Int as Number
import io.github.protopacket.test.renames.Tone
import io.github.protopacket.test.renames.Value
import io.github.protopacket.test.renames.Vec3
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertSame
import org.junit.jupiter.api.Test

/** Tests the renames & the escapes of the Kotlin code. */
class RenamesTest {

    @Test
    fun renamedStruct() {
        val coords = Vec3(first = 1, when_ = 2, copy_ = 3, count = Number(fun_ = -4))
        assertEquals(1, coords.first)
        assertEquals(-4, coords.count.fun_)
        assertEquals("""{"x":1,"when":2,"copy":3,"count":{"fun":-4}}""", coords.toJson())
        assertEquals(coords, Vec3.fromJson(coords.toJson()))
        assertEquals(coords, Vec3.decode(coords.encode()))
        assertEquals(Vec3(1, 2, 5, Number(-4)), coords.copy(copy_ = 5))
    }

    @Test
    fun renamedEnum() {
        assertSame(Tone.DEEP, Tone.fromJson("\"Dark\""))
        assertSame(Tone.CODEC_, Tone.fromTagNumber(2))
        assertEquals("\"Codec\"", Tone.CODEC_.toJson())
    }

    @Test
    fun renamedVariant() {
        assertEquals("""{"Number":7}""", Value.Count(7).toJson())
        assertEquals(Value.String("a"), Value.fromJson("""{"String":"a"}"""))
        assertEquals(Value.Companion_(1), Value.decode(Value.Companion_(1).encode()))
        assertSame(Value.Unrecognized_, Value.fromJson("\"Unrecognized\""))
        assertEquals(
            Value.Unrecognized(5, io.github.protopacket.types.ByteList.of()),
            Value.decode(byteArrayOf(5, 0)),
        )
    }
}
