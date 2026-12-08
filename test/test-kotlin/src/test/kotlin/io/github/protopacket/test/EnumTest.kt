package io.github.protopacket.test

import enums.colors.Color
import io.github.protopacket.DecodeException
import io.github.protopacket.json.JsonException
import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertSame
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

/** Tests the generated enums. */
class EnumTest {

    @Test
    fun knownCases() {
        assertSame(Color.Known.GREEN, Color.GREEN)
        assertSame(Color.GREEN, Color.fromTagNumber(2))
        assertEquals("Green", Color.GREEN.caseName())
        assertTrue(Color.GREEN.isKnown())
        assertEquals(listOf(1, 2, 3), Color.Known.entries.map(Color::tagNumber))
        assertArrayEquals(byteArrayOf(2, 0), Color.GREEN.encode())
        assertSame(Color.GREEN, Color.decode(byteArrayOf(2, 0)))
        assertEquals("\"Green\"", Color.GREEN.toJson())
        assertSame(Color.GREEN, Color.fromJson("\"Green\""))
        assertSame(Color.GREEN, Color.fromJson("2"))
    }

    @Test
    fun unrecognizedCasesAreKept() {
        val color: Color = Color.decode(byteArrayOf(9, 0))
        assertEquals(Color.Unrecognized(9), color)
        assertFalse(color.isKnown())
        assertEquals("9", color.caseName())
        assertArrayEquals(byteArrayOf(9, 0), color.encode())
        assertEquals("9", color.toJson())
        assertEquals(color, Color.fromJson("9"))
        assertEquals("Unrecognized(tagNumber=9)", color.toString())
        val name: String =
            when (color) {
                is Color.Known -> color.name
                is Color.Unrecognized -> "unrecognized"
            }
        assertEquals("unrecognized", name)
    }

    @Test
    fun invalidCases() {
        assertThrows(IllegalArgumentException::class.java) { Color.Unrecognized(2) }
        assertThrows(IllegalArgumentException::class.java) { Color.fromTagNumber(0) }
        assertThrows(DecodeException::class.java) { Color.decode(byteArrayOf(0, 0)) }
        assertThrows(JsonException::class.java) { Color.fromJson("\"Purple\"") }
    }
}
