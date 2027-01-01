package io.github.protopacket.test

import io.github.protopacket.json.JsonException
import io.github.protopacket.types.ByteList
import io.github.protopacket.types.UnknownField
import java.util.Base64
import messages.names.FunctionNames
import messages.tags.EdgeTags
import messages.versions.VersionOne
import messages.versions.VersionTwo
import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import structs.optional_fields.FloatFields

/** Tests the generated messages. */
class MessageTest {

    @Test
    fun absentFieldsHaveNoBytes() {
        assertArrayEquals(ByteArray(0), VersionTwo().encode())
        assertEquals("{}", VersionTwo().toJson())
        assertEquals(VersionTwo(), VersionTwo.decode(ByteArray(0)))
    }

    @Test
    fun unknownFieldsAreKept() {
        val two =
            VersionTwo(
                isNew = true,
                id = 7u,
                score = 1.5f,
                name = "seven",
                notes = listOf("a", "b"),
            )
        val one: VersionOne = VersionOne.decode(two.encode())
        assertEquals(7u, one.id)
        assertEquals(listOf(1, 3, 5), one.unknownFields.map(UnknownField::tagNumber))
        assertArrayEquals(two.encode(), one.encode())
        assertEquals(two, VersionTwo.decode(one.encode()))
        assertEquals(one, VersionOne.fromJson(one.toJson()))
        assertArrayEquals(two.encode(), VersionOne.fromJson(one.toJson()).encode())

        val dropped: VersionOne = one.dropUnknownFields()
        assertEquals(listOf<UnknownField>(), dropped.unknownFields)
        assertEquals(VersionTwo(id = 7u, name = "seven"), VersionTwo.decode(dropped.encode()))
        assertEquals(one, dropped.copy(unknownFields = one.unknownFields))
    }

    @Test
    fun unknownFieldsAreCheckedAndSorted() {
        val five = UnknownField(5, ByteList.of(1))
        val three = UnknownField(3, ByteList.of())
        assertEquals(
            listOf(three, five),
            VersionOne(unknownFields = listOf(five, three)).unknownFields,
        )
        assertThrows(IllegalArgumentException::class.java) {
            VersionOne(unknownFields = listOf(UnknownField(2, ByteList.of())))
        }
        assertThrows(IllegalArgumentException::class.java) {
            VersionOne(unknownFields = listOf(five, five))
        }
    }

    @Test
    fun fieldsByTagNumber() {
        val one = VersionOne(id = 7u)
        val bytes: String = Base64.getEncoder().encodeToString(byteArrayOf(7, 0, 0, 0))
        assertEquals(one, VersionOne.fromJson("""{"2":"$bytes"}"""))
        assertThrows(JsonException::class.java) { VersionOne.fromJson("""{"id":7,"2":"$bytes"}""") }
        assertEquals(VersionOne(), VersionOne.fromJson("""{"02":"","65536":1}"""))
    }

    @Test
    fun highTags() {
        val tags = EdgeTags(max = 9u)
        assertNull(tags.min)
        assertEquals(tags, EdgeTags.decode(tags.encode()))
        assertEquals(tags, EdgeTags.fromJson(tags.toJson()))
    }

    @Test
    fun orderIsTheOrderOfTheBytes() {
        assertTrue(VersionOne() < VersionOne(id = 0u))
        assertEquals(0, VersionOne(id = 1u).compareTo(VersionOne(id = 1u)))
    }

    @Test
    fun namesOfGeneratedMembersAreEscaped() {
        val names = FunctionNames(unknownFields_ = 1u, new = 2u)
        assertEquals("""{"new":2,"unknown_fields":1}""", names.toJson())
        assertEquals(listOf<UnknownField>(), names.unknownFields)
        assertEquals(names, FunctionNames.decode(names.encode()))
    }

    @Test
    fun duplicateNullOptionalFieldsAreRejected() {
        val bytes: String = Base64.getEncoder().encodeToString(byteArrayOf(7, 0, 0, 0))
        for (json in
            listOf(
                """{"id":1,"id":null}""",
                """{"id":null,"id":1}""",
                """{"id":null,"id":null}""",
                """{"id":null,"2":"$bytes"}""",
                """{"2":"$bytes","id":null}""",
                """{"9":"AQ==","9":"AQ=="}""",
            )) {
            assertThrows(JsonException::class.java, { VersionOne.fromJson(json) }, json)
        }
        for (json in
            listOf(
                """{"one":1.0,"one":null}""",
                """{"one":null,"one":1.0}""",
                """{"one":null,"one":null}""",
            )) {
            assertThrows(JsonException::class.java, { FloatFields.fromJson(json) }, json)
        }
    }
}
