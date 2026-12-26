package io.github.protopacket.test

import io.github.protopacket.DecodeException
import io.github.protopacket.json.JsonException
import io.github.protopacket.types.ByteList
import io.github.protopacket.types.Date
import io.github.protopacket.types.Int128
import io.github.protopacket.types.Nanotime
import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNotEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import structs.arrays.ArrayFields
import structs.lists.ListFields
import structs.nested.Point
import structs.optional_fields.IntegerFields
import structs.optional_fields.TimeFields
import structs.plain.Vector
import structs.sets.SetFields

/** Tests the generated structs. */
class StructTest {

    @Test
    fun requiredFields() {
        val vector = Vector(1f, 2f, 3f)
        assertEquals(2f, vector.y)
        assertEquals(vector, Vector.decode(vector.encode()))
        assertEquals("""{"x":1.0,"y":2.0,"z":3.0}""", vector.toJson())
        assertEquals("Vector(x=1.0, y=2.0, z=3.0)", vector.toString())
        assertEquals(Vector(1f, 2f, 4f), vector.copy(z = 4f))
    }

    @Test
    fun floatsAreNormalized() {
        assertEquals(Vector(0f, 0f, 0f), Vector(-0.0f, 0f, 0f))
        assertArrayEquals(Vector(0f, 0f, 0f).encode(), Vector(-0.0f, 0f, 0f).encode())
        val nan = Vector(Float.NaN, 0f, 0f)
        assertEquals(nan, Vector(Float.fromBits(0x7FC0_0001), 0f, 0f))
        assertEquals(nan.hashCode(), Vector(Float.NaN, 0f, 0f).hashCode())
        assertEquals("""{"x":"NaN","y":0.0,"z":0.0}""", nan.toJson())
    }

    @Test
    fun floatsHaveOneEncoding() {
        val negativeZero: ByteArray = HEX.parseHex("000000800000000000000000")
        val error: DecodeException =
            assertThrows(DecodeException::class.java) { Vector.decode(negativeZero) }
        assertEquals(DecodeException.Reason.INVALID_FLOAT, error.reason())
    }

    @Test
    fun optionalNumbers() {
        val absent = IntegerFields()
        assertNull(absent.one)
        val fields: IntegerFields =
            absent.copy(
                one = 0xFF.toUByte(),
                five = Int128.parseUnsigned("340282366920938463463374607431768211455"),
            )
        assertEquals(0xFF.toUByte(), fields.one)
        assertTrue(fields.toJson().startsWith("""{"one":255,"five":"3402823669"""))
        assertEquals(fields, IntegerFields.decode(fields.encode()))
        assertEquals(fields, IntegerFields.fromJson(fields.toJson()))
        assertEquals(absent, fields.copy(one = null, five = null))
        assertTrue(fields.toString().startsWith("IntegerFields(one=255, two=null"))
    }

    @Test
    fun optionalTimes() {
        val fields = TimeFields(one = Nanotime(-1), four = Date(19_000))
        assertEquals(-1L, fields.one?.nanos)
        assertEquals(Date(19_000), fields.four)
        assertNull(fields.two)
        assertEquals(fields, TimeFields.decode(fields.encode()))
    }

    @Test
    fun absentFieldsAreBeforePresentOnes() {
        val absent = IntegerFields()
        val present = IntegerFields(one = 0u)
        assertTrue(absent < present)
        assertTrue(present < IntegerFields(one = 1u))
        assertTrue(IntegerFields(one = 1u) < IntegerFields(one = 0xFF.toUByte()))
    }

    @Test
    fun collectionsAreCopied() {
        val numbers: MutableList<UInt> = mutableListOf(1u, 2u)
        val fields =
            ListFields(numbers, listOf(), listOf(), listOf(), listOf(), listOf(), null, listOf())
        numbers.add(3u)
        assertEquals(listOf(1u, 2u), fields.one)
        assertEquals(2u, fields.one[1])
        assertThrows(UnsupportedOperationException::class.java) {
            @Suppress("UNCHECKED_CAST") (fields.three as MutableList<String>).add("a")
        }
        assertEquals(fields, ListFields.decode(fields.encode()))
    }

    @Test
    fun arraysHaveTheirLength() {
        val points: List<Point> = listOf(Point(1u, 2u), Point(3u, 4u))
        val bytes: ByteList = ByteList.of(1, 2, 3)
        val array = { one: List<Float> ->
            ArrayFields(
                one,
                listOf(true, false),
                points,
                listOf(bytes, bytes),
                null,
                listOf(),
                listOf("a", "b"),
                null,
            )
        }
        assertThrows(IllegalArgumentException::class.java) {
            val _ = array(listOf(1f, 2f))
        }
        val fields: ArrayFields = array(listOf(1f, 2f, 3f))
        assertEquals(fields, ArrayFields.decode(fields.encode()))
        assertEquals(fields, ArrayFields.fromJson(fields.toJson()))
    }

    @Test
    fun setsAreInTheOrderOfTheirType() {
        val fields: SetFields = SetFields.fromJson(EMPTY_SETS)
        val sorted: SetFields =
            fields.copy(
                one = setOf(3u, UInt.MAX_VALUE, 2u),
                three = setOf(Point(2u, 1u), Point(1u, 2u)),
            )
        assertEquals(listOf(2u, 3u, UInt.MAX_VALUE), sorted.one.toList())
        assertEquals(listOf(Point(1u, 2u), Point(2u, 1u)), sorted.three.toList())
        assertEquals(sorted, SetFields.decode(sorted.encode()))
    }

    @Test
    fun jsonOfRequiredFields() {
        assertThrows(JsonException::class.java) { Vector.fromJson("""{"x":1,"y":2}""") }
        assertThrows(JsonException::class.java) { Vector.fromJson("""{"x":1,"y":2,"z":null}""") }
        assertThrows(JsonException::class.java) {
            Vector.fromJson("""{"x":1,"x":1,"y":2,"z":3}""")
        }
    }

    @Test
    fun jsonOfOptionalFields() {
        assertEquals(IntegerFields(), IntegerFields.fromJson("""{"one":null,"other":[1]}"""))
        assertNotEquals(IntegerFields(), IntegerFields.fromJson("""{"one":0}"""))
    }

    @Test
    fun jsonArrayOfFields() {
        assertEquals(Vector(1f, 2f, 3f), Vector.fromJson("[1, 2, 3]"))
        assertThrows(JsonException::class.java) { Vector.fromJson("[1, 2]") }
        assertThrows(JsonException::class.java) { Vector.fromJson("[1, 2, 3, 4]") }
        assertThrows(JsonException::class.java) { Vector.fromJson("[1, 2, null]") }
        assertEquals(
            IntegerFields(one = 1u),
            IntegerFields.fromJson("[1, null, null, null, null, null, null, null, null, null]"),
        )
    }

    private companion object {
        /** The JSON of a [SetFields] with every set empty. */
        const val EMPTY_SETS: String =
            """{"one":[],"two":[],"three":[],"four":[],"five":[],"seven":[],"eight":[]}"""
    }
}
