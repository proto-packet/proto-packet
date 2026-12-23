package io.github.protopacket.test;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;

import io.github.protopacket.Mapped;
import io.github.protopacket.Packet;
import io.github.protopacket.types.BooleanList;
import io.github.protopacket.types.ByteList;
import io.github.protopacket.types.IntList;

import messages.collections.Collections;
import messages.collections.CollectionsBuilder;
import messages.collections.Entry;
import messages.collections.EntryBuilder;
import messages.tags.EdgeTags;
import messages.tags.EdgeTagsBuilder;
import messages.tags.UnorderedTags;
import messages.tags.UnorderedTagsBuilder;

import org.junit.jupiter.api.Test;

import structs.empty.Empty;
import structs.empty.EmptyBuilder;
import structs.lists.ListFields;
import structs.lists.ListFieldsBuilder;
import structs.lists.Tree;
import structs.lists.TreeBuilder;
import structs.nested.Point;
import structs.nested.PointBuilder;
import structs.types.SpecialTypes;
import structs.types.SpecialTypesBuilder;

import variants.shapes.Shape;
import variants.shapes.ShapeBuilder;
import variants.shapes.ShapeTwo;
import variants.shapes.ShapeTwoBuilder;

import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.UUID;

/** Tests the builders, with the collections of the program mapped to the sources of values. */
class BuilderTest {

    /**
     * Checks that the {@code builder} encodes to the bytes of the native {@code value}.
     *
     * @param builder the builder
     * @param value the native value
     */
    private static void check(Object builder, Packet value) {
        byte[] bytes = value.encode();
        assertArrayEquals(bytes, Forms.encode(builder), value.toString());
        Forms.assertEncodes(bytes, builder);
    }

    /**
     * Creates an entry.
     *
     * @param key the key
     * @param value the value
     * @return the entry
     */
    private static Entry entry(String key, int value) {
        return new Entry().withKey(key).withValue(value);
    }

    @Test
    void messageTags() {
        // the fields are declared in another order than their tag numbers
        check(
                new UnorderedTagsBuilder().withThree("c").withOne("a").withTwo("bb"),
                new UnorderedTags().withThree("c").withOne("a").withTwo("bb"));
        check(
                new UnorderedTagsBuilder().withThree("c").withTwo(""),
                new UnorderedTags().withThree("c").withTwo(""));
        check(new EdgeTagsBuilder().withMin(1).withMax(-1), new EdgeTags().withMin(1).withMax(-1));
        check(new EdgeTagsBuilder().withMax(0), new EdgeTags().withMax(0));

        // a field that is cleared is absent
        check(new EdgeTagsBuilder().withMin(1).withoutMin(), new EdgeTags());
    }

    @Test
    void mappedLists() {
        // the elements of the program are mapped to their sources when the list is written
        List<Integer> numbers = List.of(1, 22, 333);
        List<Map.Entry<String, Integer>> items = List.of(Map.entry("k", 1), Map.entry("", -1));
        check(
                new CollectionsBuilder()
                        .withOne(IntList.of(1, 2, 255))
                        .withTwo(Mapped.list(numbers, String::valueOf))
                        .withThree(
                                Mapped.list(
                                        items,
                                        (Map.Entry<String, Integer> item) ->
                                                new EntryBuilder()
                                                        .withKey(item.getKey())
                                                        .withValue(item.getValue()))),
                new Collections()
                        .withOne(IntList.of(1, 2, 255))
                        .withTwo(List.of("1", "22", "333"))
                        .withThree(List.of(entry("k", 1), entry("", -1))));

        // a mapped list without elements is still present
        List<Integer> none = List.of();
        check(
                new CollectionsBuilder()
                        .withTwo(Mapped.list(none, String::valueOf))
                        .withThree(Mapped.list(none, (Integer number) -> new EntryBuilder())),
                new Collections().withTwo(List.of()).withThree(List.of()));

        // each kind of element
        ListFields fields =
                new ListFields(
                        IntList.of(1, 2, -1),
                        BooleanList.of(true, false),
                        List.of("a", "", "long text"),
                        List.of(new Point(1, 2), new Point(3, 4)),
                        List.of(
                                new SpecialTypes(UUID.randomUUID(), "x"),
                                new SpecialTypes(new UUID(0, 0), "")),
                        List.of(ByteList.of((byte) 1, (byte) 2), ByteList.of()),
                        List.of(new Empty(), new Empty()));
        check(
                new ListFieldsBuilder(
                        fields.one(),
                        fields.two(),
                        Mapped.list(fields.three(), String::strip),
                        Mapped.list(
                                fields.four(),
                                (Point point) -> new PointBuilder(point.x(), point.y())),
                        Mapped.list(
                                fields.five(),
                                (SpecialTypes special) ->
                                        new SpecialTypesBuilder(special.one(), special.two())),
                        fields.six(),
                        Mapped.list(fields.eight(), (Empty empty) -> new EmptyBuilder())),
                fields);

        // a builder with a list of itself, mapped by a function that calls itself
        Tree tree =
                new Tree(
                        1,
                        List.of(
                                new Tree(
                                        2, List.of(new Tree(3, List.of()), new Tree(4, List.of()))),
                                new Tree(5, List.of())));
        check(treeBuilder(tree), tree);

        // a case of a variant
        check(ShapeTwoBuilder.polygon(IntList.of(3, 4)), new ShapeTwo.Polygon(IntList.of(3, 4)));
    }

    /**
     * Creates the builder of a tree, with the builders of its children.
     *
     * @param tree the tree
     * @return the builder
     */
    private static TreeBuilder treeBuilder(Tree tree) {
        return new TreeBuilder(
                tree.value(), Mapped.list(tree.children(), BuilderTest::treeBuilder));
    }

    @Test
    void mappedMapsAndSets() {
        // the values of a map of the program are mapped to their sources
        Map<String, Integer> counts = new TreeMap<>(Map.of("a", 1, "b", 2));
        Map<Entry, Entry> entries = new TreeMap<>(Map.of(entry("k", 1), entry("v", 2)));
        check(
                new CollectionsBuilder()
                        .withSeven(Mapped.values(counts, (Integer count) -> count * 10))
                        .withEight(
                                Mapped.values(
                                        entries,
                                        (Entry value) ->
                                                new EntryBuilder()
                                                        .withKey(value.key().orElseThrow())
                                                        .withValue(value.valueOrDefault()))),
                new Collections()
                        .withSeven(Map.of("a", 10, "b", 20))
                        .withEight(Map.of(entry("k", 1), entry("v", 2))));

        // the keys of a map and the elements of a set are in any order, and are written in order
        check(
                new CollectionsBuilder()
                        .withSeven(Map.of("z", 1, "y", 2, "x", 3))
                        .withTen(List.of(entry("b", 2), entry("a", 1), entry("b", 2))),
                new Collections()
                        .withSeven(Map.of("x", 3, "y", 2, "z", 1))
                        .withTen(new TreeSet<>(List.of(entry("a", 1), entry("b", 2)))));
    }

    @Test
    void variants() {
        check(ShapeBuilder.circle(0), new Shape.Circle(0));
        check(ShapeBuilder.circle(-1), new Shape.Circle(-1));
        check(ShapeBuilder.square(new PointBuilder(1, 2)), new Shape.Square(new Point(1, 2)));
        check(ShapeBuilder.square(new Point(1, 2)), new Shape.Square(new Point(1, 2)));
        check(ShapeBuilder.text(""), new Shape.Text(""));
        check(ShapeBuilder.text("hi"), new Shape.Text("hi"));
        check(ShapeBuilder.flag(false), new Shape.Flag(false));
        check(ShapeBuilder.flag(true), new Shape.Flag(true));

        // an unrecognized case is written as its tag number and its bytes
        ByteList bytes = ByteList.of((byte) 1, (byte) 2);
        check(ShapeBuilder.unrecognized(9, bytes), new Shape.Unrecognized(9, bytes));
    }
}
