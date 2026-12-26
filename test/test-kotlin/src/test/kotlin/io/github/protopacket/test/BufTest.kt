package io.github.protopacket.test

import io.github.protopacket.types.Int128
import io.github.protopacket.unsigned.UIntList
import io.github.protopacket.unsigned.UShortList
import messages.collections.Collections
import messages.collections.CollectionsBuf
import messages.fields.IntegerFields
import messages.fields.IntegerFieldsBuf
import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

/** Tests the setters of the bufs of messages, which add, remove and resize fields. */
class BufTest {

    /**
     * A generator of pseudo-random numbers from the [state], so a test goes through many orders of
     * changes, the same ones each time.
     */
    private class Steps(private var state: Long) {

        /** Gets the next number below the [limit]. */
        fun next(limit: Long): Long {
            this.state = this.state * 6_364_136_223_846_793_005L + 1_442_695_040_888_963_407L
            return (this.state ushr 33) % limit
        }

        /** Gets the next number of 64 bits, from three steps. */
        fun nextBits(): Long = (next(1L shl 31) shl 33) or (next(1L shl 31) shl 2) or next(4)
    }

    /** Gets a number of 128 bits with the [value] as its high half. */
    private fun wide(value: Long): Int128 = Int128(value, value.inv())

    @Test
    fun integerFields() {
        // a field that is added or removed moves the others in place, and the buf stays the
        // encoding of the native message
        val steps = Steps(7)
        for (run in 0 until 20) {
            var value = IntegerFields()
            val buf: IntegerFieldsBuf = IntegerFieldsBuf.from(value)
            for (step in 0 until 100) {
                val field: Long = steps.next(10)
                val isPresent: Boolean = steps.next(3) != 0L
                val bits: Long = if (isPresent) steps.nextBits() else 0
                when (field.toInt()) {
                    0 -> {
                        val one: UByte? = if (isPresent) bits.toUByte() else null
                        value = value.copy(one = one)
                        buf.setOne(one)
                    }
                    1 -> {
                        val two: UShort? = if (isPresent) bits.toUShort() else null
                        value = value.copy(two = two)
                        buf.setTwo(two)
                    }
                    2 -> {
                        val three: UInt? = if (isPresent) bits.toUInt() else null
                        value = value.copy(three = three)
                        buf.setThree(three)
                    }
                    3 -> {
                        val four: ULong? = if (isPresent) bits.toULong() else null
                        value = value.copy(four = four)
                        buf.setFour(four)
                    }
                    4 -> {
                        val five: Int128? = if (isPresent) wide(bits) else null
                        value = value.copy(five = five)
                        buf.setFive(five)
                    }
                    5 -> {
                        val six: Byte? = if (isPresent) bits.toByte() else null
                        value = value.copy(six = six)
                        buf.setSix(six)
                    }
                    6 -> {
                        val seven: Short? = if (isPresent) bits.toShort() else null
                        value = value.copy(seven = seven)
                        buf.setSeven(seven)
                    }
                    7 -> {
                        val eight: Int? = if (isPresent) bits.toInt() else null
                        value = value.copy(eight = eight)
                        buf.setEight(eight)
                    }
                    8 -> {
                        val nine: Long? = if (isPresent) bits else null
                        value = value.copy(nine = nine)
                        buf.setNine(nine)
                    }
                    else -> {
                        val ten: Int128? = if (isPresent) wide(bits) else null
                        value = value.copy(ten = ten)
                        buf.setTen(ten)
                    }
                }
                val message = "run: $run, step: $step"
                assertArrayEquals(value.encode(), buf.encode(), message)
                assertEquals(value, buf.decode(), message)
                Forms.assertSameValue(value, buf, message)
            }
            IntegerFieldsBuf.of(buf.encode())
        }
    }

    @Test
    fun collectionFields() {
        // the values of a field of a variable size move in place too
        val steps = Steps(11)
        for (run in 0 until 20) {
            var value = Collections()
            val buf: CollectionsBuf = CollectionsBuf.from(value)
            for (step in 0 until 100) {
                val isPresent: Boolean = steps.next(3) != 0L
                val length: Int = steps.next(4).toInt()
                when (steps.next(3).toInt()) {
                    0 -> {
                        val one: UIntList? =
                            if (isPresent) UIntList.copyOf(List(length) { it.toUInt() }) else null
                        value = value.copy(one = one)
                        buf.setOne(one)
                    }
                    1 -> {
                        val two: List<String>? =
                            if (isPresent) List(length) { "x".repeat(it) } else null
                        value = value.copy(two = two)
                        buf.setTwo(two)
                    }
                    else -> {
                        val number: UShort = length.toUShort()
                        val four: UShortList? =
                            if (isPresent) UShortList.copyOf(List(3) { number }) else null
                        value = value.copy(four = four)
                        buf.setFour(four)
                    }
                }
                val message = "run: $run, step: $step"
                assertArrayEquals(value.encode(), buf.encode(), message)
                Forms.assertSameValue(value, buf, message)
            }
            CollectionsBuf.of(buf.encode())
        }
    }
}
