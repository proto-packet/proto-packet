package io.github.protopacket.test

import io.github.protopacket.json.JsonException
import io.github.protopacket.types.IntList
import io.github.protopacket.unsigned.UIntList
import io.github.protopacket.unsigned.ULongList
import io.github.protopacket.unsigned.UShortList
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNotEquals
import org.junit.jupiter.api.Assertions.assertSame
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Test
import structs.maps.MapFields
import structs.maps.MapFieldsBuf
import structs.optional_fields.IntegerFields

/** Tests the unsigned types of the generated types, and the lists of them. */
class UnsignedTest {

    @Test
    fun largestValues() {
        val fields =
            IntegerFields(
                one = UByte.MAX_VALUE,
                two = UShort.MAX_VALUE,
                three = UInt.MAX_VALUE,
                four = ULong.MAX_VALUE,
            )
        val json = """{"one":255,"two":65535,"three":4294967295,"four":"18446744073709551615"}"""
        assertEquals(json, fields.toJson())
        assertEquals(fields, IntegerFields.fromJson(fields.toJson()))
        assertEquals(fields, IntegerFields.decode(fields.encode()))
        assertThrows(JsonException::class.java) { IntegerFields.fromJson("""{"three":-1}""") }
        assertThrows(JsonException::class.java) {
            IntegerFields.fromJson("""{"three":4294967296}""")
        }
    }

    @Test
    fun keysAreInTheOrderOfTheirType() {
        val empty = MapFields(mapOf(), mapOf(), mapOf(), mapOf(), mapOf(), null, mapOf())
        val fields: MapFields =
            empty.copy(
                one = mapOf(UInt.MAX_VALUE to 1uL, 2u to ULong.MAX_VALUE),
                five = mapOf(UByte.MAX_VALUE to sortedMapOf(), 1.toUByte() to sortedMapOf()),
            )
        assertEquals(listOf(2u, UInt.MAX_VALUE), fields.one.keys.toList())
        assertEquals(listOf(1.toUByte(), UByte.MAX_VALUE), fields.five.keys.toList())
        assertEquals(ULong.MAX_VALUE, fields.one[2u])
        assertEquals(fields, MapFields.decode(fields.encode()))
        assertEquals(fields, MapFields.fromJson(fields.toJson()))

        // a view of the bytes has the same keys
        val buf: MapFieldsBuf = MapFieldsBuf.from(fields)
        assertEquals(1uL, buf.one[UInt.MAX_VALUE])
        assertEquals(fields.one, buf.one)
    }

    @Test
    fun lists() {
        val values: List<UInt> = listOf(1u, UInt.MAX_VALUE)
        val list: UIntList = UIntList.copyOf(values)
        assertEquals(values, list)
        assertEquals(list, values)
        assertEquals(values.hashCode(), list.hashCode())
        assertEquals(values.toString(), list.toString())
        assertEquals(UInt.MAX_VALUE, list.getUInt(1))
        assertEquals(1, list.indexOf(UInt.MAX_VALUE))
        assertSame(list, UIntList.copyOf(list))
        assertNotEquals(list, UIntList.copyOf(listOf(1u)))
        assertNotEquals(list, IntList.of(1, -1))
        assertThrows(IndexOutOfBoundsException::class.java) { assertEquals(0u, list[2]) }

        val shorts: List<UShort> = listOf(1u, UShort.MAX_VALUE)
        val shortList: UShortList = UShortList.copyOf(shorts)
        assertEquals(shorts, shortList)
        assertEquals(shorts.hashCode(), shortList.hashCode())
        assertEquals(UShort.MAX_VALUE, shortList.getUShort(1))

        val longs: List<ULong> = listOf(1u, ULong.MAX_VALUE)
        val longList: ULongList = ULongList.copyOf(longs)
        assertEquals(longs, longList)
        assertEquals(longs.hashCode(), longList.hashCode())
        assertEquals(ULong.MAX_VALUE, longList.getULong(1))
    }
}
