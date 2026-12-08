package io.github.protopacket.test

import io.github.protopacket.DecodeException
import io.github.protopacket.Packet
import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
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
    private fun functions(vector: Vector): Functions =
        this.functions.getOrPut(vector.type) { Functions(vector.type) }

    @Test
    fun everyLineIsAVector() {
        assertTrue(allVectors().isNotEmpty())
    }

    /**
     * Decodes each vector to the value, which writes the JSON & encodes to the bytes, & reads the
     * JSON to the value.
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
     * prefix & one appended `0` byte fails to decode, or decodes to a value that encodes to exactly
     * the changed bytes.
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

    /** Gets every flipped bit, every shorter prefix & one appended `0` byte of the [bytes]. */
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
