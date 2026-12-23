package io.github.protopacket.test

import io.github.protopacket.DecodeException
import io.github.protopacket.json.JsonException
import io.github.protopacket.types.Float128
import io.github.protopacket.types.Float16
import io.github.protopacket.types.Probability32
import io.github.protopacket.types.Probability8
import java.math.BigDecimal
import java.math.BigInteger
import numbers.big_ints.BigIntCase
import numbers.big_ints.BigIntMessage
import numbers.fixed.FixedCase
import numbers.fixed.FixedFields
import numbers.fixed.FixedMessage
import numbers.fixed.Prices
import numbers.floats.FloatCase
import numbers.floats.FloatMessage
import numbers.probabilities.ProbabilityMessage
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

/**
 * Tests the generated types of the floats, the decimals, the probabilities and the big integers.
 */
class NumbersTest {

    @Test
    fun floats() {
        // an `f16` is a number in JSON, and an `f128` is text so it keeps its precision
        val message =
            FloatMessage(
                one = Float16.of(0.1),
                two = Float128.parse("0.1"),
                three = listOf(Float128.NAN, Float128.NEG_INFINITY),
            )
        assertEquals("""{"one":0.1,"two":"0.1","three":["NaN","-Infinity"]}""", message.toJson())
        assertEquals(message, FloatMessage.fromJson(message.toJson()))
        assertEquals(message, FloatMessage.decode(message.encode()))
        assertThrows(JsonException::class.java) { FloatMessage.fromJson("""{"two":0.1}""") }
        assertThrows(JsonException::class.java) { FloatMessage.fromJson("""{"one":65520}""") }

        // `-0.0` and a NaN other than the one NaN aren't values
        for (hex in listOf("01000080", "0100017e")) {
            val error: DecodeException =
                assertThrows(DecodeException::class.java) { FloatCase.decode(HEX.parseHex(hex)) }
            assertEquals(DecodeException.Reason.INVALID_FLOAT, error.reason())
        }
    }

    @Test
    fun decimals() {
        // a decimal is given the scale of its type, and one with more digits is rejected
        val prices = Prices(BigDecimal("9.9"), BigDecimal.ONE)
        assertEquals(BigDecimal("9.90"), prices.low)
        assertEquals(BigDecimal("1.00"), prices.copy(low = BigDecimal("1")).low)
        assertThrows(IllegalArgumentException::class.java) {
            prices.copy(low = BigDecimal("0.001"))
        }
        assertThrows(IllegalArgumentException::class.java) {
            Prices(BigDecimal("1e8"), BigDecimal.ONE)
        }
        assertEquals(BigDecimal("-1.0000000000"), FixedCase.Large(BigDecimal("-1")).value)

        // Collections of decimals check and scale their elements and map entries when set.
        val fields =
            FixedFields(
                one = BigDecimal.ONE,
                two = BigDecimal.ONE,
                three = BigDecimal.ZERO,
                four = BigDecimal.ONE,
                five = null,
                six = listOf(BigDecimal("1.5")),
                seven = listOf(BigDecimal("2"), BigDecimal("-3.25")),
                eight = setOf(BigDecimal("4.0")),
                nine = mapOf(BigDecimal("5.5") to BigDecimal("6.2")),
                ten = listOf(prices),
            )
        assertEquals(listOf(BigDecimal("1.50")), fields.six)
        assertEquals(
            listOf(BigDecimal("2.0000000000"), BigDecimal("-3.2500000000")),
            fields.seven,
        )
        assertEquals(BigDecimal("4"), fields.eight.first())
        assertEquals(BigDecimal("5.50"), fields.nine.firstKey())
        assertEquals(BigDecimal("6.20000"), fields.nine[BigDecimal("5.50")])
        assertThrows(IllegalArgumentException::class.java) {
            fields.copy(six = listOf(BigDecimal("0.001")))
        }
        assertThrows(IllegalArgumentException::class.java) {
            fields.copy(seven = listOf(BigDecimal.ZERO, BigDecimal("0.00000000001")))
        }
        assertThrows(IllegalArgumentException::class.java) {
            fields.copy(eight = setOf(BigDecimal("1.5")))
        }
        assertThrows(IllegalArgumentException::class.java) {
            fields.copy(nine = mapOf(BigDecimal("0.001") to BigDecimal.ONE))
        }
        assertThrows(IllegalArgumentException::class.java) {
            fields.copy(nine = mapOf(BigDecimal.ONE to BigDecimal("0.000001")))
        }
        assertThrows(IllegalArgumentException::class.java) {
            FixedMessage(three = mapOf(BigDecimal("0.001") to "bad"))
        }

        // a decimal is its text, and it is a text key
        val message =
            FixedMessage(
                one = BigDecimal("-0.5"),
                two = BigDecimal("9".repeat(38)),
                three = mapOf(BigDecimal("2") to "two", BigDecimal("-2") to "minus two"),
            )
        assertEquals(
            """{"one":"-0.50","two":"${"9".repeat(38)}","three":{"-2.00":"minus two","2.00":"two"}}""",
            message.toJson(),
        )
        assertEquals(message, FixedMessage.fromJson(message.toJson()))
        assertEquals(message, FixedMessage.decode(message.encode()))

        // shorter text and an integer are read, and a float number or more digits aren't
        assertEquals(BigDecimal("7.50"), FixedMessage.fromJson("""{"one":"7.5"}""").one)
        assertEquals(BigDecimal("-7.00"), FixedMessage.fromJson("""{"one":-7}""").one)
        for (json in listOf("\"7.555\"", "7.5", "\"1000000000\"", "10000000000", "\"x\"")) {
            assertThrows(
                JsonException::class.java,
                { FixedMessage.fromJson("""{"one":$json}""") },
                json,
            )
        }

        // a scaled integer of more than `P` digits is rejected
        val bytes: ByteArray = Prices(BigDecimal.ONE, BigDecimal.ONE).encode()
        bytes[12] = 0x7F
        val error: DecodeException =
            assertThrows(DecodeException::class.java) { Prices.decode(bytes) }
        assertEquals(DecodeException.Reason.INVALID_FIXED, error.reason())
    }

    @Test
    fun probabilities() {
        // a probability is its number, which is read back as the same probability
        val message = ProbabilityMessage(one = Probability8(51.toByte()), two = Probability32.ONE)
        assertEquals("""{"one":0.2,"two":1.0}""", message.toJson())
        assertEquals(message, ProbabilityMessage.fromJson(message.toJson()))
        assertEquals(
            Probability8(128.toByte()),
            ProbabilityMessage.fromJson("""{"one":0.5}""").one,
        )
        for (json in listOf("-0.1", "1.01", "2", "\"0.5\"")) {
            assertThrows(
                JsonException::class.java,
                { ProbabilityMessage.fromJson("""{"one":$json}""") },
                json,
            )
        }
    }

    @Test
    fun bigInts() {
        // a `bigint` is its decimal text, and it is a text key
        val max: BigInteger = BigInteger.TWO.pow(128) - BigInteger.ONE
        val message =
            BigIntMessage(
                one = BigInteger.valueOf(-129),
                two = listOf(BigInteger.ZERO, max),
                three =
                    mapOf(BigInteger.valueOf(7) to "seven", BigInteger.valueOf(-1) to "minus one"),
            )
        assertEquals(
            """{"one":"-129","two":["0","$max"],"three":{"-1":"minus one","7":"seven"}}""",
            message.toJson(),
        )
        assertEquals(message, BigIntMessage.fromJson(message.toJson()))
        assertEquals(message, BigIntMessage.decode(message.encode()))
        assertEquals(BigInteger.valueOf(-5), BigIntMessage.fromJson("""{"one":-5}""").one)

        // a `bigint` case is its fewest bytes after the tag
        assertEquals("01007fff", HEX.formatHex(BigIntCase.Value(BigInteger.valueOf(-129)).encode()))
        for (hex in listOf("010000", "01007f00", "0100ffff")) {
            val error: DecodeException =
                assertThrows(DecodeException::class.java) { BigIntCase.decode(HEX.parseHex(hex)) }
            assertEquals(DecodeException.Reason.INVALID_BIG_INT, error.reason())
        }
        assertTrue(BigIntCase.Value(BigInteger.ONE) < BigIntCase.Value(BigInteger.TWO))
    }
}
