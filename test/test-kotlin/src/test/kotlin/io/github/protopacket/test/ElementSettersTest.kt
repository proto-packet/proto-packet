package io.github.protopacket.test

import io.github.protopacket.EncodeException
import io.github.protopacket.Packet
import io.github.protopacket.types.ByteList
import io.github.protopacket.types.FloatList
import io.github.protopacket.types.IntList
import java.util.UUID
import messages.collections.Collections
import messages.collections.CollectionsBuf
import messages.collections.Entry
import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import structs.arrays.ArrayFields
import structs.arrays.ArrayFieldsBuf
import structs.arrays.ArrayFieldsMut
import structs.arrays.ArrayFieldsViewMut
import structs.empty.Empty
import structs.lists.Tree
import structs.lists.TreeBuf
import structs.maps.MapFields
import structs.maps.MapFieldsBuf
import structs.nested.Point
import structs.sets.SetFields
import structs.sets.SetFieldsBuf
import structs.types.SpecialTypes

/** Tests the setters of one element of a list, an array, a set or a map in a mut and a buf. */
class ElementSettersTest {

    @Test
    fun arrayElements() {
        // an element of an array in the header is set in place by a mut and a buf
        val expected: ArrayFields =
            arrays()
                .copy(
                    one = listOf(1f, 9f, 3f),
                    two = listOf(true, true),
                    three = listOf(Point(7, 7), Point(3, 4)),
                    four = listOf(bytes(1, 2, 3), bytes(0, 0, 0)),
                )
        val encoded: ByteArray = arrays().encode()
        val buf: ArrayFieldsBuf = ArrayFieldsBuf.from(arrays())
        setHeader(ArrayFieldsMut.of(encoded))
        setHeader(buf)
        assertArrayEquals(expected.encode(), encoded)
        assertArrayEquals(expected.encode(), buf.encode())

        // an element of a list or an array in the tail is set by writing the field again
        val tail: ArrayFieldsBuf = ArrayFieldsBuf.from(arrays())
        tail.setSixAt(1, IntList.of(9, 9))
        tail.setSevenAt(0, "long text")
        assertThrows(IndexOutOfBoundsException::class.java) { tail.setSixAt(2, IntList.of(0, 0)) }
        assertThrows(IndexOutOfBoundsException::class.java) { tail.setSevenAt(2, "") }
        val written: ArrayFields =
            arrays()
                .copy(
                    six = listOf(IntList.of(1, 2), IntList.of(9, 9)),
                    seven = listOf("long text", "bc"),
                )
        assertArrayEquals(written.encode(), tail.encode())
        assertEquals(written, ArrayFieldsBuf.of(tail.encode()).decode())
    }

    @Test
    fun optionalElements() {
        // an absent array has no elements in any form
        val mut: ArrayFieldsMut = ArrayFieldsMut.of(arrays().encode())
        assertThrows(IndexOutOfBoundsException::class.java) { mut.setFiveAt(0, 1) }
        val buf: ArrayFieldsBuf = ArrayFieldsBuf.from(arrays())
        assertThrows(IndexOutOfBoundsException::class.java) { buf.setFiveAt(0, 1) }
        assertThrows(IndexOutOfBoundsException::class.java) { buf.setEightAt(0, ByteList.of()) }
        assertArrayEquals(arrays().encode(), buf.encode())

        // an element of a present array is set in every form
        val eight: List<ByteList> = listOf(bytes(1), bytes(2))
        val present: ArrayFields = arrays().copy(five = listOf(1, 2, 3, 4), eight = eight)
        val fived: ArrayFields = present.copy(five = listOf(1, 9, 3, 4))
        val encoded: ByteArray = present.encode()
        val presentBuf: ArrayFieldsBuf = ArrayFieldsBuf.from(present)
        for (view: ArrayFieldsViewMut in listOf(ArrayFieldsMut.of(encoded), presentBuf)) {
            view.setFiveAt(1, 9)
            assertThrows(IndexOutOfBoundsException::class.java) { view.setFiveAt(4, 9) }
        }
        assertArrayEquals(fived.encode(), encoded)
        assertArrayEquals(fived.encode(), presentBuf.encode())

        // an element of a present array in the tail is set by writing the field again
        presentBuf.setEightAt(0, bytes(7, 7))
        assertArrayEquals(
            fived.copy(eight = listOf(bytes(7, 7), bytes(2))).encode(),
            presentBuf.encode(),
        )
    }

    @Test
    fun mapEntries() {
        val value: MapFields =
            emptyMaps()
                .copy(
                    one = mapOf(1 to 10L, 3 to 30L),
                    two = mapOf("b" to "x"),
                    seven = mapOf(4 to Empty()),
                )
        val buf: MapFieldsBuf = MapFieldsBuf.from(value)

        // a key is added in order, and a key that is there gets the new value
        for ((key, entry) in listOf(2 to 20L, 3 to 33L, 0 to 0L, 9 to -1L)) {
            buf.setOneEntry(key, entry)
        }
        buf.setTwoEntry("a", "y")
        val special = SpecialTypes(KEY, "v")
        buf.setThreeEntry(Point(1, 2), special)
        buf.setSevenEntry(2, Empty())
        val expected: MapFields =
            value.copy(
                one = mapOf(0 to 0L, 1 to 10L, 2 to 20L, 3 to 33L, 9 to -1L),
                two = mapOf("a" to "y", "b" to "x"),
                three = mapOf(Point(1, 2) to special),
                seven = mapOf(2 to Empty(), 4 to Empty()),
            )
        assertArrayEquals(expected.encode(), buf.encode())

        // a removed key is gone, and a key that isn't there changes nothing
        assertTrue(buf.removeOneEntry(1))
        assertFalse(buf.removeOneEntry(5))
        for (key in listOf("a", "b")) {
            assertTrue(buf.removeTwoEntry(key), key)
        }
        val removed: MapFields =
            expected.copy(one = mapOf(0 to 0L, 2 to 20L, 3 to 33L, 9 to -1L), two = mapOf())
        assertArrayEquals(removed.encode(), buf.encode())
        assertEquals(removed, MapFieldsBuf.of(buf.encode()).decode())
    }

    @Test
    fun absentMaps() {
        // an absent map gets its first entry, and a key is never removed from it
        val buf: MapFieldsBuf = MapFieldsBuf.from(emptyMaps())
        assertFalse(buf.removeSixEntry(KEY))
        buf.setSixEntry(KEY, FloatList.of(1f, 2f))
        val expected: MapFields = emptyMaps().copy(six = mapOf(KEY to FloatList.of(1f, 2f)))
        assertArrayEquals(expected.encode(), buf.encode())
        assertEquals(expected, MapFieldsBuf.of(buf.encode()).decode())
    }

    @Test
    fun setElements() {
        // a set adds and removes in order, and an absent set gets its first element
        val value =
            SetFields(
                setOf(7),
                setOf("a"),
                setOf(),
                setOf(),
                setOf(),
                null,
                setOf(Empty()),
                setOf(true),
            )
        val buf: SetFieldsBuf = SetFieldsBuf.from(value)
        assertTrue(buf.addTwoElement("b"))
        assertFalse(buf.addTwoElement("b"))
        assertTrue(buf.removeOneElement(7))
        assertFalse(buf.removeOneElement(7))
        assertFalse(buf.removeSixElement(KEY))
        assertTrue(buf.addSixElement(KEY))
        assertTrue(buf.addEightElement(false))
        assertTrue(buf.removeSevenElement(Empty()))
        val expected: SetFields =
            value.copy(
                one = setOf(),
                two = setOf("a", "b"),
                six = setOf(KEY),
                seven = setOf(),
                eight = setOf(false, true),
            )
        assertArrayEquals(expected.encode(), buf.encode())
        assertEquals(expected, SetFieldsBuf.of(buf.encode()).decode())
    }

    @Test
    fun messageElements() {
        val buf: CollectionsBuf = CollectionsBuf.from(Collections())

        // an absent field has no elements, and an absent map gets its first entry
        assertThrows(IndexOutOfBoundsException::class.java) { buf.setOneAt(0, 1) }
        assertThrows(IndexOutOfBoundsException::class.java) { buf.setFourAt(0, 1) }
        buf.setSevenEntry("k", 5)

        buf.setOne(IntList.of(1, 2, 3))
        buf.setOneAt(2, 9)
        buf.setTwo(listOf("a", "b"))
        buf.setTwoAt(0, "long")
        buf.setThree(listOf(Entry()))
        val entry = Entry(key = "e", value = 4)
        buf.setThreeAt(0, entry)
        assertTrue(buf.addTenElement(entry))
        assertFalse(buf.addTenElement(entry))
        val expected =
            Collections(
                one = listOf(1, 2, 9),
                two = listOf("long", "b"),
                three = listOf(entry),
                seven = mapOf("k" to 5),
                ten = setOf(entry),
            )
        assertEquals(expected, buf.decode())
        assertArrayEquals(expected.encode(), buf.encode())

        // removing the last entry leaves an empty map
        assertTrue(buf.removeSevenEntry("k"))
        assertFalse(buf.removeSevenEntry("k"))
        assertEquals(expected.copy(seven = mapOf()), CollectionsBuf.of(buf.encode()).decode())
    }

    @Test
    fun levels() {
        // an element that is set in a list is a level below the first
        val buf: TreeBuf = TreeBuf.from(trees(1))
        buf.setChildren(listOf(trees(1)))
        buf.setChildrenAt(0, trees(Packet.MAX_NESTED_LEVELS - 1))
        val expected = Tree(1, listOf(trees(Packet.MAX_NESTED_LEVELS - 1)))
        assertArrayEquals(expected.encode(), buf.encode())
        assertThrows(EncodeException::class.java) {
            buf.setChildrenAt(0, trees(Packet.MAX_NESTED_LEVELS))
        }
        assertThrows(EncodeException::class.java) {
            buf.setChildren(listOf(trees(Packet.MAX_NESTED_LEVELS)))
        }
        assertArrayEquals(expected.encode(), buf.encode())
    }

    private companion object {

        /** The key of the maps and the sets. */
        val KEY: UUID = UUID(1, 2)

        /** Creates the [ArrayFields] the tests set the elements of. */
        fun arrays(): ArrayFields =
            ArrayFields(
                one = listOf(1f, 2f, 3f),
                two = listOf(true, false),
                three = listOf(Point(1, 2), Point(3, 4)),
                four = listOf(bytes(1, 2, 3), bytes(4, 5, 6)),
                six = listOf(IntList.of(1, 2), IntList.of(3, 4)),
                seven = listOf("a", "bc"),
            )

        /** Sets an element of each array in the header of the `view`. */
        fun setHeader(view: ArrayFieldsViewMut) {
            view.setOneAt(1, 9f)
            view.setTwoAt(1, true)
            view.setThreeAt(0, Point(7, 7))
            view.setFourAt(1, bytes(0, 0, 0))
            assertThrows(IndexOutOfBoundsException::class.java) { view.setOneAt(3, 0f) }
            assertThrows(IndexOutOfBoundsException::class.java) { view.setTwoAt(-1, true) }
        }

        /** Creates a [ByteList] of the `values`. */
        fun bytes(vararg values: Int): ByteList =
            ByteList.wrap(ByteArray(values.size) { values[it].toByte() })

        /** Creates a [MapFields] with every map empty. */
        fun emptyMaps(): MapFields =
            MapFields(mapOf(), mapOf(), mapOf(), mapOf(), mapOf(), null, mapOf())

        /** Nests trees `levels` deep. */
        fun trees(levels: Int): Tree {
            var tree = Tree(levels, listOf())
            for (level in levels - 1 downTo 1) {
                tree = Tree(level, listOf(tree))
            }
            return tree
        }
    }
}
