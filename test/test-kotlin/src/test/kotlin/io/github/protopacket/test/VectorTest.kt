package io.github.protopacket.test

import io.github.protopacket.DecodeException
import io.github.protopacket.EncodeException
import io.github.protopacket.Packet
import io.github.protopacket.json.JsonException
import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.DynamicTest
import org.junit.jupiter.api.DynamicTest.dynamicTest
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.TestFactory

/** Tests the generated types on the test vectors of every language. */
class VectorTest {

    /** The functions of the types of the vectors, by their names. */
    private val functions: MutableMap<String, Functions> = HashMap()

    /** Gets the functions of the type of the [vector]. */
    private fun functions(vector: Vector): Functions = functions(vector.type)

    /** Gets the functions of the type with the schema [name]. */
    private fun functions(name: String): Functions =
        this.functions.getOrPut(name) { Functions(name) }

    @Test
    fun everyLineIsAVector() {
        assertTrue(allVectors().isNotEmpty())
    }

    /**
     * Decodes each vector to the value, which writes the JSON and encodes to the bytes, and reads
     * the JSON to the value.
     */
    @TestFactory
    fun vectors(): List<DynamicTest> =
        allVectors().map { vector: Vector ->
            dynamicTest(vector.toString()) {
                val functions: Functions = functions(vector)
                val value: Packet = functions.decode(vector.bytes())
                assertEquals(vector.json, value.toJson())
                assertEquals(vector.hex, HEX.formatHex(value.encode()))
                val read: Packet = functions.fromJson(vector.json)
                assertEquals(vector.hex, HEX.formatHex(read.encode()))
                assertEquals(value, read)
                assertEquals(value.hashCode(), read.hashCode())
                assertEquals(vector.json, read.toJson())
            }
        }

    /**
     * Checks that each vector is the only encoding of its value: every flipped bit, every shorter
     * prefix and one appended `0` byte fails to decode, or decodes to a value that encodes to
     * exactly the changed bytes.
     */
    @TestFactory
    fun oneEncoding(): List<DynamicTest> =
        allVectors().map { vector: Vector ->
            dynamicTest(vector.toString()) {
                val functions: Functions = functions(vector)
                for (changed in changes(vector.bytes())) {
                    val decoded: Packet =
                        try {
                            functions.decode(changed)
                        } catch (_: DecodeException) {
                            continue
                        }
                    assertArrayEquals(changed, decoded.encode(), decoded.toString())
                }
            }
        }

    /**
     * Checks that the type and its ref reject each invalid vector, with the reason of the vector.
     */
    @TestFactory
    fun invalid(): List<DynamicTest> {
        assertTrue(invalidVectors().isNotEmpty())
        return invalidVectors().map { vector: InvalidVector ->
            dynamicTest(vector.toString()) {
                val bytes: ByteArray = vector.bytes()
                val decoded: DecodeException =
                    assertThrows(DecodeException::class.java) {
                        functions(vector.type).decode(bytes)
                    }
                assertEquals(vector.reason(), decoded.reason())
                val checked: DecodeException =
                    assertThrows(DecodeException::class.java) {
                        Forms.of(vector.type).ref(bytes, 0, bytes.size)
                    }
                assertEquals(vector.reason(), checked.reason())
            }
        }
    }

    /** Reads the text of each JSON vector to its bytes, or checks that one has no other. */
    @TestFactory
    fun json(): List<DynamicTest> {
        assertTrue(jsonVectors().isNotEmpty())
        return jsonVectors().map { vector: JsonVector ->
            dynamicTest(vector.toString()) {
                val functions: Functions = functions(vector.type)
                val json: String? = vector.json
                if (json == null) {
                    val value: Packet = functions.decode(HEX.parseHex(vector.hex))
                    val error: EncodeException =
                        assertThrows(EncodeException::class.java) { value.toJson() }
                    assertEquals(EncodeException.Reason.TOO_LARGE, error.reason())
                } else if (vector.hex == null) {
                    assertThrows(JsonException::class.java) { functions.fromJson(json) }
                } else {
                    val read: Packet = functions.fromJson(json)
                    assertEquals(vector.hex, HEX.formatHex(read.encode()))
                }
            }
        }
    }

    /** Gets every flipped bit, every shorter prefix and one appended `0` byte of the [bytes]. */
    private fun changes(bytes: ByteArray): List<ByteArray> {
        val changes: MutableList<ByteArray> = ArrayList()
        for (offset in bytes.indices) {
            for (bit in 0 until 8) {
                val changed: ByteArray = bytes.clone()
                changed[offset] = (changed[offset].toInt() xor (1 shl bit)).toByte()
                changes.add(changed)
            }
            changes.add(bytes.copyOf(offset))
        }
        changes.add(bytes.copyOf(bytes.size + 1))
        return changes
    }
}
