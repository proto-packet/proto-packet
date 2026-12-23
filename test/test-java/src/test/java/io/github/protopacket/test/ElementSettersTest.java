package io.github.protopacket.test;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.github.protopacket.EncodeException;
import io.github.protopacket.Packet;
import io.github.protopacket.types.BooleanList;
import io.github.protopacket.types.ByteList;
import io.github.protopacket.types.FloatList;
import io.github.protopacket.types.IntList;
import io.github.protopacket.types.ShortList;

import messages.collections.Collections;
import messages.collections.CollectionsBuf;
import messages.collections.Entry;

import org.junit.jupiter.api.Test;

import structs.arrays.ArrayFields;
import structs.arrays.ArrayFieldsBuf;
import structs.arrays.ArrayFieldsMut;
import structs.arrays.ArrayFieldsViewMut;
import structs.empty.Empty;
import structs.lists.Tree;
import structs.lists.TreeBuf;
import structs.maps.MapFields;
import structs.maps.MapFieldsBuf;
import structs.nested.Point;
import structs.sets.SetFields;
import structs.sets.SetFieldsBuf;
import structs.types.SpecialTypes;

import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.UUID;

/** Tests the setters of one element of a list, an array, a set or a map in every form. */
class ElementSettersTest {

    /** The key of the maps and the sets. */
    private static final UUID KEY = new UUID(1, 2);

    /**
     * Creates the {@link ArrayFields} the tests set the elements of.
     *
     * @return the value
     */
    private static ArrayFields arrays() {
        return new ArrayFields(
                FloatList.of(1, 2, 3),
                BooleanList.of(true, false),
                List.of(new Point(1, 2), new Point(3, 4)),
                List.of(
                        ByteList.of((byte) 1, (byte) 2, (byte) 3),
                        ByteList.of((byte) 4, (byte) 5, (byte) 6)),
                List.of(IntList.of(1, 2), IntList.of(3, 4)),
                List.of("a", "bc"));
    }

    /**
     * Sets an element of each array in the header of the {@code view}.
     *
     * @param view the view
     */
    private static void setHeader(ArrayFieldsViewMut view) {
        view.setOneAt(1, 9);
        view.setTwoAt(1, true);
        view.setThreeAt(0, new Point(7, 7));
        view.setFourAt(1, ByteList.of((byte) 0, (byte) 0, (byte) 0));
        assertThrows(IndexOutOfBoundsException.class, () -> view.setOneAt(3, 0));
        assertThrows(IndexOutOfBoundsException.class, () -> view.setTwoAt(-1, true));
    }

    /**
     * Creates a {@link MapFields} with every map empty.
     *
     * @return the value
     */
    private static MapFields emptyMaps() {
        return new MapFields(Map.of(), Map.of(), Map.of(), Map.of(), Map.of(), Map.of());
    }

    /**
     * Nests trees.
     *
     * @param levels the levels
     * @return the tree
     */
    private static Tree trees(int levels) {
        Tree tree = new Tree(levels, List.of());
        for (int level = levels - 1; level > 0; level--) {
            tree = new Tree(level, List.of(tree));
        }
        return tree;
    }

    @Test
    void arrayElements() throws Exception {
        // an element of an array in the header is set in place by the struct, a mut and a buf
        ArrayFields expected = arrays();
        setHeader(expected);
        assertEquals(
                arrays().withOne(FloatList.of(1, 9, 3))
                        .withTwo(BooleanList.of(true, true))
                        .withThree(List.of(new Point(7, 7), new Point(3, 4)))
                        .withFour(
                                List.of(
                                        ByteList.of((byte) 1, (byte) 2, (byte) 3),
                                        ByteList.of((byte) 0, (byte) 0, (byte) 0))),
                expected);
        byte[] bytes = arrays().encode();
        ArrayFieldsBuf buf = ArrayFieldsBuf.from(arrays());
        setHeader(ArrayFieldsMut.of(bytes));
        setHeader(buf);
        assertArrayEquals(expected.encode(), bytes);
        assertArrayEquals(expected.encode(), buf.encode());

        // an element of a list or an array in the tail is set by writing the field again
        ArrayFieldsBuf tail = ArrayFieldsBuf.from(arrays());
        tail.setSixAt(1, IntList.of(9, 9));
        tail.setSevenAt(0, "long text");
        assertThrows(IndexOutOfBoundsException.class, () -> tail.setSixAt(2, IntList.of(0, 0)));
        assertThrows(IndexOutOfBoundsException.class, () -> tail.setSevenAt(2, ""));
        expected = arrays();
        expected.setSixAt(1, IntList.of(9, 9));
        expected.setSevenAt(0, "long text");
        assertArrayEquals(expected.encode(), tail.encode());
        assertEquals(expected, ArrayFieldsBuf.of(tail.encode()).decode());
    }

    @Test
    void optionalElements() throws Exception {
        // an absent array has no elements in any form
        ArrayFields value = arrays();
        assertThrows(IndexOutOfBoundsException.class, () -> value.setFiveAt(0, (short) 1));
        assertThrows(IndexOutOfBoundsException.class, () -> value.setEightAt(0, ByteList.of()));
        ArrayFieldsMut mut = ArrayFieldsMut.of(arrays().encode());
        assertThrows(IndexOutOfBoundsException.class, () -> mut.setFiveAt(0, (short) 1));
        ArrayFieldsBuf buf = ArrayFieldsBuf.from(arrays());
        assertThrows(IndexOutOfBoundsException.class, () -> buf.setFiveAt(0, (short) 1));
        assertThrows(IndexOutOfBoundsException.class, () -> buf.setEightAt(0, ByteList.of()));
        assertArrayEquals(arrays().encode(), buf.encode());

        // an element of a present array is set in every form
        List<ByteList> eight = List.of(ByteList.of((byte) 1), ByteList.of((byte) 2));
        ArrayFields present =
                arrays().withFive(ShortList.of((short) 1, (short) 2, (short) 3, (short) 4))
                        .withEight(eight);
        ArrayFields fived =
                arrays().withFive(ShortList.of((short) 1, (short) 9, (short) 3, (short) 4))
                        .withEight(eight);
        byte[] bytes = present.encode();
        ArrayFieldsBuf presentBuf = ArrayFieldsBuf.from(present);
        for (ArrayFieldsViewMut view : List.of(present, ArrayFieldsMut.of(bytes), presentBuf)) {
            view.setFiveAt(1, (short) 9);
            assertThrows(IndexOutOfBoundsException.class, () -> view.setFiveAt(4, (short) 9));
        }
        assertEquals(fived, present);
        assertArrayEquals(fived.encode(), bytes);
        assertArrayEquals(fived.encode(), presentBuf.encode());

        // an element of a present array in the tail is set by writing the field again
        ArrayFields expected =
                fived.withEight(List.of(ByteList.of((byte) 7, (byte) 7), ByteList.of((byte) 2)));
        present.setEightAt(0, ByteList.of((byte) 7, (byte) 7));
        presentBuf.setEightAt(0, ByteList.of((byte) 7, (byte) 7));
        assertEquals(expected, present);
        assertArrayEquals(expected.encode(), presentBuf.encode());
    }

    @Test
    void mapEntries() throws Exception {
        MapFields value =
                emptyMaps()
                        .withOne(Map.of(1, 10L, 3, 30L))
                        .withTwo(Map.of("b", "x"))
                        .withSeven(Map.of(4, new Empty()));
        MapFieldsBuf buf = MapFieldsBuf.from(value);

        // a key is added in order, and a key that is there gets the new value
        long[][] entries = {{2, 20}, {3, 33}, {0, 0}, {9, -1}};
        for (long[] entry : entries) {
            buf.setOneEntry((int) entry[0], entry[1]);
            value.setOneEntry((int) entry[0], entry[1]);
        }
        buf.setTwoEntry("a", "y");
        value.setTwoEntry("a", "y");
        SpecialTypes special = new SpecialTypes(KEY, "v");
        buf.setThreeEntry(new Point(1, 2), special);
        value.setThreeEntry(new Point(1, 2), special);
        buf.setSevenEntry(2, new Empty());
        value.setSevenEntry(2, new Empty());
        assertEquals(Map.of(0, 0L, 1, 10L, 2, 20L, 3, 33L, 9, -1L), value.one());
        assertArrayEquals(value.encode(), buf.encode());

        // a removed key is gone, and a key that isn't there changes nothing
        assertTrue(buf.removeOneEntry(1));
        assertTrue(value.removeOneEntry(1));
        assertFalse(buf.removeOneEntry(5));
        assertFalse(value.removeOneEntry(5));
        for (String key : List.of("a", "b")) {
            assertTrue(buf.removeTwoEntry(key), key);
            assertTrue(value.removeTwoEntry(key), key);
        }
        assertArrayEquals(value.encode(), buf.encode());
        assertEquals(value, MapFieldsBuf.of(buf.encode()).decode());
    }

    @Test
    void absentMaps() throws Exception {
        // an absent map gets its first entry, and a key is never removed from it
        MapFields value = emptyMaps();
        MapFieldsBuf buf = MapFieldsBuf.from(value);
        assertFalse(value.removeSixEntry(KEY));
        assertFalse(buf.removeSixEntry(KEY));
        value.setSixEntry(KEY, FloatList.of(1, 2));
        buf.setSixEntry(KEY, FloatList.of(1, 2));
        assertEquals(Map.of(KEY, FloatList.of(1, 2)), value.six().orElseThrow());
        assertArrayEquals(value.encode(), buf.encode());
        assertEquals(value, MapFieldsBuf.of(buf.encode()).decode());
    }

    @Test
    void setElements() throws Exception {
        // a set adds and removes in order, and an absent set gets its first element
        SetFields value =
                new SetFields(
                        Set.of(7),
                        Set.of("a"),
                        Set.of(),
                        Set.of(),
                        Set.of(),
                        Set.of(new Empty()),
                        Set.of(true));
        SetFieldsBuf buf = SetFieldsBuf.from(value);
        assertTrue(buf.addTwoElement("b"));
        assertFalse(buf.addTwoElement("b"));
        assertTrue(value.addTwoElement("b"));
        assertFalse(value.addTwoElement("b"));
        assertTrue(buf.removeOneElement(7));
        assertFalse(buf.removeOneElement(7));
        assertTrue(value.removeOneElement(7));
        assertFalse(buf.removeSixElement(KEY));
        assertTrue(buf.addSixElement(KEY));
        assertTrue(value.addSixElement(KEY));
        assertTrue(buf.addEightElement(false));
        assertTrue(value.addEightElement(false));
        assertTrue(buf.removeSevenElement(new Empty()));
        assertTrue(value.removeSevenElement(new Empty()));
        assertEquals(Set.of("a", "b"), value.two());
        assertArrayEquals(value.encode(), buf.encode());
        assertEquals(value, SetFieldsBuf.of(buf.encode()).decode());
    }

    @Test
    void messageElements() throws Exception {
        CollectionsBuf buf = CollectionsBuf.from(new Collections());

        // an absent field has no elements, and an absent map gets its first entry
        assertThrows(IndexOutOfBoundsException.class, () -> buf.setOneAt(0, 1));
        assertThrows(IndexOutOfBoundsException.class, () -> buf.setFourAt(0, (short) 1));
        buf.setSevenEntry("k", 5);

        buf.setOne(IntList.of(1, 2, 3));
        buf.setOneAt(2, 9);
        buf.setTwo(List.of("a", "b"));
        buf.setTwoAt(0, "long");
        buf.setThree(List.of(new Entry()));
        Entry entry = new Entry().withKey("e").withValue(4);
        buf.setThreeAt(0, entry);
        buf.setFour(ShortList.of((short) 1, (short) 2, (short) 3));
        buf.setFourAt(1, (short) 7);
        buf.setFive(BooleanList.of(new boolean[10]));
        buf.setFiveAt(9, true);
        assertTrue(buf.addTenElement(entry));
        Collections expected =
                new Collections()
                        .withOne(IntList.of(1, 2, 9))
                        .withTwo(List.of("long", "b"))
                        .withThree(List.of(entry))
                        .withFour(ShortList.of((short) 1, (short) 7, (short) 3))
                        .withFive(
                                BooleanList.of(
                                        false, false, false, false, false, false, false, false,
                                        false, true))
                        .withSeven(Map.of("k", 5))
                        .withTen(Set.of(entry));
        assertEquals(expected, buf.decode());
        assertArrayEquals(expected.encode(), buf.encode());

        // removing the last entry leaves an empty map
        assertTrue(buf.removeSevenEntry("k"));
        assertEquals(expected.withSeven(Map.of()), buf.decode());
        assertEquals(expected, CollectionsBuf.of(buf.encode()).decode());
    }

    @Test
    void levels() throws Exception {
        // an element that is set in a list is a level below the first
        TreeBuf buf = TreeBuf.from(trees(1));
        buf.setChildren(List.of(trees(1)));
        buf.setChildrenAt(0, trees(Packet.MAX_NESTED_LEVELS - 1));
        Tree expected = new Tree(1, List.of(trees(Packet.MAX_NESTED_LEVELS - 1)));
        assertArrayEquals(expected.encode(), buf.encode());
        assertThrows(
                EncodeException.class, () -> buf.setChildrenAt(0, trees(Packet.MAX_NESTED_LEVELS)));
        assertThrows(
                EncodeException.class,
                () -> buf.setChildren(List.of(trees(Packet.MAX_NESTED_LEVELS))));
        assertArrayEquals(expected.encode(), buf.encode());
    }
}
