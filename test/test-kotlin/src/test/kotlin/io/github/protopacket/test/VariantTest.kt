package io.github.protopacket.test

import io.github.protopacket.json.JsonException
import io.github.protopacket.types.ByteList
import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertSame
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import structs.nested.Point
import variants.empty_cases.Value
import variants.optional_cases.FloatCases
import variants.optional_cases.IntegerCases
import variants.shapes.Shape

/** Tests the generated variants. */
class VariantTest {

    @Test
    fun cases() {
        val shape: Shape = Shape.Square(Point(1u, 2u))
        assertEquals(2, shape.tagNumber())
        assertEquals(shape, Shape.decode(shape.encode()))
        assertEquals("""{"Square":{"x":1,"y":2}}""", shape.toJson())
        assertEquals(shape, Shape.fromJson(shape.toJson()))
        assertEquals("Square(value=Point(x=1, y=2))", shape.toString())
        val area: UInt =
            when (shape) {
                is Shape.Circle -> 3u * shape.value * shape.value
                is Shape.Square -> 1u
                is Shape.Text -> 0u
                is Shape.Flag -> 0u
                is Shape.Unrecognized -> 0u
            }
        assertEquals(1u, area)
    }

    @Test
    fun casesWithoutValues() {
        assertSame(Value.None, Value.decode(Value.None.encode()))
        assertEquals("\"None\"", Value.None.toJson())
        assertSame(Value.None, Value.fromJson("\"None\""))
        assertSame(Value.None, Value.fromJson("""{"None":null}"""))
        assertSame(Value.None, Value.fromJson("""{"1":""}"""))
        assertEquals("None", Value.None.toString())
        assertThrows(JsonException::class.java) { Value.fromJson("\"Number\"") }
    }

    @Test
    fun unrecognizedCasesAreKept() {
        val bytes: ByteArray = byteArrayOf(9, 0, 1, 2)
        val shape: Shape = Shape.decode(bytes)
        assertEquals(Shape.Unrecognized(9, ByteList.of(1, 2)), shape)
        assertEquals(9, shape.tagNumber())
        assertArrayEquals(bytes, shape.encode())
        assertEquals("""{"9":"AQI="}""", shape.toJson())
        assertEquals(shape, Shape.fromJson(shape.toJson()))
        assertThrows(IllegalArgumentException::class.java) { Shape.Unrecognized(1, ByteList.of()) }
    }

    @Test
    fun optionalValuesAreNullable() {
        val absent = IntegerCases.One(null)
        assertNull(absent.value)
        assertEquals(absent, IntegerCases.decode(absent.encode()))
        assertEquals("""{"One":null}""", absent.toJson())
        assertEquals(absent, IntegerCases.fromJson(absent.toJson()))
        val present = IntegerCases.One(0xFF.toUByte())
        assertEquals("""{"One":255}""", present.toJson())
        assertEquals(present, IntegerCases.decode(present.encode()))
        assertEquals(FloatCases.One(0f), FloatCases.One(-0.0f))
        assertEquals(FloatCases.One(null), FloatCases.decode(FloatCases.One(null).encode()))
    }

    @Test
    fun orderIsTheOrderOfTheBytes() {
        assertTrue(Shape.Circle(2u) < Shape.Circle(1u).let { Shape.Text("a") })
        assertTrue(Shape.Circle(1u) < Shape.Circle(2u))
    }
}
