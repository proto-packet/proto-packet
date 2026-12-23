package io.github.protopacket.test

import io.github.protopacket.Mapped
import io.github.protopacket.Packet
import io.github.protopacket.Source
import io.github.protopacket.types.BooleanList
import io.github.protopacket.types.ByteList
import io.github.protopacket.types.IntList
import java.util.UUID
import messages.collections.Collections
import messages.collections.CollectionsBuilder
import messages.collections.Entry
import messages.collections.EntryBuilder
import messages.tags.EdgeTags
import messages.tags.EdgeTagsBuilder
import messages.tags.UnorderedTags
import messages.tags.UnorderedTagsBuilder
import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Test
import structs.empty.Empty
import structs.empty.EmptyBuilder
import structs.lists.ListFields
import structs.lists.ListFieldsBuilder
import structs.lists.Tree
import structs.lists.TreeBuilder
import structs.nested.Point
import structs.nested.PointBuilder
import structs.types.SpecialTypes
import structs.types.SpecialTypesBuilder
import variants.shapes.Shape
import variants.shapes.ShapeBuilder
import variants.shapes.ShapeTwo
import variants.shapes.ShapeTwoBuilder

/** Tests the builders, with the collections of the program mapped to the sources of values. */
class BuilderTest {

    /** Checks that the [builder] encodes to the bytes of the native [value]. */
    private fun check(builder: Source<*>, value: Packet) {
        val bytes: ByteArray = value.encode()
        assertArrayEquals(bytes, Forms.encode(builder), value.toString())
        Forms.assertEncodes(bytes, builder)
    }

    @Test
    fun messageTags() {
        // the fields are declared in another order than their tag numbers
        check(
            UnorderedTagsBuilder(three = "c", one = "a", two = "bb"),
            UnorderedTags(three = "c", one = "a", two = "bb"),
        )
        check(UnorderedTagsBuilder(three = "c", two = ""), UnorderedTags(three = "c", two = ""))
        check(EdgeTagsBuilder(min = 1, max = -1), EdgeTags(min = 1, max = -1))
        check(EdgeTagsBuilder(max = 0), EdgeTags(max = 0))
        check(EdgeTagsBuilder(), EdgeTags())
    }

    @Test
    fun mappedLists() {
        // the elements of the program are mapped to their sources when the list is written
        val numbers: List<Int> = listOf(1, 22, 333)
        val items: List<Pair<String, Int>> = listOf("k" to 1, "" to -1)
        check(
            CollectionsBuilder(
                one = IntList.of(1, 2, 255),
                two = Mapped.list(numbers) { number: Int -> number.toString() },
                three =
                    Mapped.list(items) { (key, value): Pair<String, Int> ->
                        EntryBuilder(key = key, value = value)
                    },
            ),
            Collections(
                one = listOf(1, 2, 255),
                two = listOf("1", "22", "333"),
                three = listOf(Entry(key = "k", value = 1), Entry(key = "", value = -1)),
            ),
        )

        // a mapped list without elements is still present
        val none: List<Int> = listOf()
        check(
            CollectionsBuilder(
                two = Mapped.list(none) { number: Int -> number.toString() },
                three = Mapped.list(none) { _: Int -> EntryBuilder() },
            ),
            Collections(two = listOf(), three = listOf()),
        )

        // each kind of element
        val fields =
            ListFields(
                one = listOf(1, 2, -1),
                two = listOf(true, false),
                three = listOf("a", "", "long text"),
                four = listOf(Point(1, 2), Point(3, 4)),
                five = listOf(SpecialTypes(UUID.randomUUID(), "x"), SpecialTypes(UUID(0, 0), "")),
                six = listOf(ByteList.of(1, 2), ByteList.of()),
                eight = listOf(Empty(), Empty()),
            )
        check(
            ListFieldsBuilder(
                one = fields.one,
                two = BooleanList.of(true, false),
                three = Mapped.list(fields.three) { text: String -> text.trim() },
                four = Mapped.list(fields.four) { point: Point -> PointBuilder(point.x, point.y) },
                five =
                    Mapped.list(fields.five) { special: SpecialTypes ->
                        SpecialTypesBuilder(special.one, special.two)
                    },
                six = fields.six,
                eight = Mapped.list(fields.eight) { _: Empty -> EmptyBuilder() },
            ),
            fields,
        )

        // a builder with a list of itself, mapped by a function that calls itself
        val tree =
            Tree(
                1,
                listOf(Tree(2, listOf(Tree(3, listOf()), Tree(4, listOf()))), Tree(5, listOf())),
            )
        check(treeBuilder(tree), tree)

        // a case of a variant
        check(ShapeTwoBuilder.polygon(IntList.of(3, 4)), ShapeTwo.Polygon(listOf(3, 4)))
    }

    /** Creates the builder of the [tree], with the builders of its children. */
    private fun treeBuilder(tree: Tree): TreeBuilder =
        TreeBuilder(tree.value, Mapped.list(tree.children) { child: Tree -> treeBuilder(child) })

    @Test
    fun mappedMapsAndSets() {
        // the values of a map of the program are mapped to their sources
        val counts: Map<String, Int> = sortedMapOf("a" to 1, "b" to 2)
        val entries: Map<Entry, Entry> =
            sortedMapOf(Entry(key = "k", value = 1) to Entry(key = "v", value = 2))
        check(
            CollectionsBuilder(
                seven = Mapped.values(counts) { count: Int -> count * 10 },
                eight =
                    Mapped.values(entries) { value: Entry ->
                        EntryBuilder(key = value.key, value = value.value)
                    },
            ),
            Collections(
                seven = mapOf("a" to 10, "b" to 20),
                eight = mapOf(Entry(key = "k", value = 1) to Entry(key = "v", value = 2)),
            ),
        )

        // the keys of a map and the elements of a set are in any order, and are written in order
        check(
            CollectionsBuilder(
                seven = mapOf("z" to 1, "y" to 2, "x" to 3),
                ten =
                    listOf(
                        Entry(key = "b", value = 2),
                        Entry(key = "a", value = 1),
                        Entry(key = "b", value = 2),
                    ),
            ),
            Collections(
                seven = mapOf("x" to 3, "y" to 2, "z" to 1),
                ten = setOf(Entry(key = "a", value = 1), Entry(key = "b", value = 2)),
            ),
        )
    }

    @Test
    fun variants() {
        check(ShapeBuilder.circle(0), Shape.Circle(0))
        check(ShapeBuilder.circle(-1), Shape.Circle(-1))
        check(ShapeBuilder.square(PointBuilder(1, 2)), Shape.Square(Point(1, 2)))
        check(ShapeBuilder.square(Point(1, 2)), Shape.Square(Point(1, 2)))
        check(ShapeBuilder.text(""), Shape.Text(""))
        check(ShapeBuilder.text("hi"), Shape.Text("hi"))
        check(ShapeBuilder.flag(false), Shape.Flag(false))
        check(ShapeBuilder.flag(true), Shape.Flag(true))

        // an unrecognized case is written as its tag number and its bytes
        val bytes: ByteList = ByteList.of(1, 2)
        check(ShapeBuilder.unrecognized(9, bytes), Shape.Unrecognized(9, bytes))
    }
}
