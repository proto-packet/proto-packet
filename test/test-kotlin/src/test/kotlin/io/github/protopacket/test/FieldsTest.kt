package io.github.protopacket.test

import io.github.protopacket.MessageView
import io.github.protopacket.MutableMessage
import io.github.protopacket.Packet
import io.github.protopacket.codec.MessageReader
import io.github.protopacket.test.Forms.Companion.call
import io.github.protopacket.types.ByteList
import io.github.protopacket.types.UnknownField
import java.lang.reflect.Method
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.Optional
import messages.nested.NamedFields
import messages.nested.NamedFieldsBuf
import messages.optional_fields.GeneralFields
import messages.optional_fields.GeneralFieldsBuf
import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertSame
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.DynamicTest
import org.junit.jupiter.api.DynamicTest.dynamicTest
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.TestFactory

/** Tests the functions that get and drop the fields of any message by their tag numbers. */
class FieldsTest {

    @Test
    fun someKnownFields() {
        checkSubsets("messages.versions.VersionOne", mapOf(2 to 2))
    }

    @Test
    fun highKnownFields() {
        checkSubsets("messages.tags.EdgeTags", mapOf(1 to 1, 65_535 to 4))
    }

    @Test
    fun noKnownFields() {
        checkSubsets("messages.empty.Empty", mapOf())
    }

    /** Checks the fields of each vector of a message, whose known ones are what the getters get. */
    @TestFactory
    fun vectors(): List<DynamicTest> {
        val tests: MutableList<DynamicTest> = ArrayList()
        for (vector in allVectors()) {
            val forms: Forms = Forms.of(vector.type)
            if (Forms.getters(forms.view).any { it.name == "getUnknownFields" }) {
                tests.add(
                    dynamicTest(vector.toString()) {
                        val fields: List<UnknownField> = fields(vector.bytes())
                        assertArrayEquals(vector.bytes(), message(fields))
                        check(forms, fields, knownFields(forms, fields))
                    }
                )
            }
        }
        assertFalse(tests.isEmpty())
        return tests
    }

    @Test
    fun nestedMessages() {
        // a message in a field keeps the fields it doesn't know
        val unknown: UnknownField = field(6, "unknown".toByteArray())
        val label: ByteArray = message(listOf(field(1, "text".toByteArray()), unknown))
        val bytes: ByteArray = message(listOf(field(3, label), unknown))
        val expected: ByteArray = message(listOf(field(3, label)))

        val value: NamedFields = NamedFields.decode(bytes).dropUnknownFields()
        assertArrayEquals(expected, value.encode())
        assertEquals(listOf(unknown), value.three?.unknownFields)

        val buf: NamedFieldsBuf = NamedFieldsBuf.of(bytes)
        buf.dropUnknownFields()
        assertArrayEquals(expected, buf.encode())
        assertEquals(listOf(unknown), buf.three?.unknownFields)
    }

    @Test
    fun emptyOptionalFields() {
        // a field that is present and empty is present
        val value = GeneralFields(one = Optional.empty())
        assertEquals(Optional.empty<Boolean>(), value.getField(1))
        assertEquals(GeneralFields(), value.dropField(1))

        val buf: GeneralFieldsBuf = GeneralFieldsBuf.from(value)
        assertEquals(Optional.empty<Boolean>(), buf.asRef().getField(1))
        assertEquals(Optional.empty<Boolean>(), buf.getField(1))
        assertTrue(buf.dropField(1))
        assertNull(buf.getField(1))
        assertArrayEquals(ByteArray(0), buf.encode())
    }

    /**
     * Checks each message of the type with the full [name] that has some of the [FIELDS], with the
     * values of the [known] ones by their tag numbers.
     */
    private fun checkSubsets(name: String, known: Map<Int, Any>) {
        for (present in 0 until (1 shl FIELDS.size)) {
            val fields: List<UnknownField> = FIELDS.filterIndexed { index: Int, _ ->
                present and (1 shl index) != 0
            }
            check(Forms.of(name), fields, known)
        }
    }

    /**
     * Checks that each of the [forms] of a message with the [fields] gets and drops each field, and
     * drops the unknown ones, with the values of the [known] ones by their tag numbers.
     */
    private fun check(forms: Forms, fields: List<UnknownField>, known: Map<Int, Any>) {
        val bytes: ByteArray = message(fields)
        val padded: ByteArray = Forms.padded(bytes)
        val value: MessageView<*> = forms.decode(bytes) as MessageView<*>
        val ref: MessageView<*> = forms.ref(padded, 3, 3 + bytes.size) as MessageView<*>
        for (tagNumber in TAG_NUMBERS + fields.map(UnknownField::tagNumber)) {
            val path = "${forms.type.simpleName} $fields $tagNumber"
            val field: UnknownField? = fields.find { it.tagNumber == tagNumber }
            val expected: Any? = if (field == null) null else known[tagNumber] ?: field.value
            val left: ByteArray = message(fields.filter { it != field })

            val buf: MutableMessage<*> = forms.buf(bytes) as MutableMessage<*>
            for (form in listOf(value, ref, buf)) {
                Forms.assertSameValue(expected, form.getField(tagNumber), path)
            }

            val copy: MessageView<*> = call(value, "dropField", tagNumber) as MessageView<*>
            assertArrayEquals(left, Forms.encode(copy), path)
            assertNull(copy.getField(tagNumber), path)
            assertSame(copy, call(copy, "dropField", tagNumber), path)
            assertEquals(forms.decode(left), copy, path)
            assertArrayEquals(bytes, Forms.encode(value), path)

            val before: Any = checkNotNull(call(buf, "asRef"))
            assertEquals(field != null, buf.dropField(tagNumber), path)
            assertArrayEquals(left, Forms.encode(buf), path)
            assertNull(buf.getField(tagNumber), path)
            assertFalse(buf.dropField(tagNumber), path)
            assertArrayEquals(bytes, Forms.encode(before), path)
        }

        val left: ByteArray = message(fields.filter { it.tagNumber in known })
        val copy: Any = checkNotNull(call(value, "dropUnknownFields"))
        assertArrayEquals(left, Forms.encode(copy), fields.toString())
        assertEquals(forms.decode(left), copy)
        val buf: MutableMessage<*> = forms.buf(bytes) as MutableMessage<*>
        buf.dropUnknownFields()
        assertArrayEquals(left, Forms.encode(buf), fields.toString())
    }

    /**
     * Gets the values of the [fields] that the type of the [forms] knows, by their tag numbers.
     *
     * The getter of a tag number is the one that has a value in a message with only that field.
     */
    private fun knownFields(forms: Forms, fields: List<UnknownField>): Map<Int, Any> {
        val value: Packet = forms.decode(message(fields))
        val known: MutableMap<Int, Any> = HashMap()
        for (field in fields) {
            val single: Packet = forms.decode(message(listOf(field)))
            for (getter: Method in Forms.getters(forms.view)) {
                if (getter.name != "getUnknownFields" && Forms.invoke(getter, single) != null) {
                    known[field.tagNumber] = checkNotNull(Forms.invoke(getter, value))
                }
            }
        }
        return known
    }

    /**
     * Gets the fields of an encoded message from its [bytes], in the order of their tag numbers.
     */
    private fun fields(bytes: ByteArray): List<UnknownField> {
        val fields: MutableList<UnknownField> = ArrayList()
        val reader = MessageReader(bytes, 0, bytes.size)
        while (reader.next()) {
            fields.add(
                UnknownField(
                    reader.tagNumber(),
                    ByteList.copyOf(bytes, reader.start(), reader.end()),
                )
            )
        }
        return fields
    }

    companion object {

        /**
         * The fields that the messages are made of, in the order of their tag numbers.
         *
         * The tag numbers are on both sides of 64, which is the last one that is a bit. Each type
         * has some of the fields, and the values of the others can be any bytes.
         */
        private val FIELDS: List<UnknownField> =
            listOf(
                field(1, byteArrayOf(1, 0, 0, 0)),
                field(2, byteArrayOf(2, 0, 0, 0)),
                field(64, byteArrayOf()),
                field(65, byteArrayOf(1, 2, 3)),
                field(65_535, byteArrayOf(4, 0, 0, 0)),
            )

        /** The tag numbers that are checked in every message, which has a few of them or none. */
        private val TAG_NUMBERS: Set<Int> =
            setOf(
                Int.MIN_VALUE,
                -1,
                0,
                1,
                2,
                3,
                4,
                63,
                64,
                65,
                66,
                65_535,
                65_536,
                65_537,
                65_601,
                Int.MAX_VALUE,
            )

        /** Creates a field with the [tagNumber] and the encoded [value]. */
        private fun field(tagNumber: Int, value: ByteArray): UnknownField =
            UnknownField(tagNumber, ByteList.of(*value))

        /**
         * Encodes a message with the [fields], which are in the order of their tag numbers, without
         * the runtime.
         */
        private fun message(fields: List<UnknownField>): ByteArray {
            if (fields.isEmpty()) {
                return ByteArray(0)
            }
            val (low: List<UnknownField>, high: List<UnknownField>) =
                fields.partition { it.tagNumber <= 64 }
            var end: Int = 4 * (fields.size - 1)
            val bytes: ByteBuffer =
                ByteBuffer.allocate(10 + 2 * high.size + end + fields.sumOf { it.value.size })
            bytes.order(ByteOrder.LITTLE_ENDIAN).putShort(high.size.toShort())
            bytes.putLong(low.fold(0L) { bits: Long, it -> bits or (1L shl (it.tagNumber - 1)) })
            high.forEach { bytes.putShort(it.tagNumber.toShort()) }
            for (field in fields.dropLast(1)) {
                end += field.value.size
                bytes.putInt(end)
            }
            fields.forEach { bytes.put(it.value.toByteArray()) }
            return bytes.array()
        }
    }
}
