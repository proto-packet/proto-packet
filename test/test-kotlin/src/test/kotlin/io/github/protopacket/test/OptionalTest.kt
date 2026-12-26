package io.github.protopacket.test

import java.util.Optional
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test
import structs.optional_values.Color
import structs.optional_values.OptionalValues
import structs.optional_values.Shape

/** Tests the optional values that aren't optional fields. */
class OptionalTest {

    @Test
    fun optionalsInsideOptionalsAreOptional() {
        val values: OptionalValues =
            empty().copy(four = Optional.empty(), five = Optional.of("five"))
        assertEquals(Optional.empty<UByte>(), values.four)
        assertEquals(values, OptionalValues.decode(values.encode()))
        assertEquals(values, OptionalValues.fromJson(values.toJson()))
        assertEquals(null, empty().four)
    }

    @Test
    fun optionalElements() {
        val values: OptionalValues =
            empty()
                .copy(
                    one = listOf(Optional.of(1u), Optional.empty()),
                    three =
                        mapOf(
                            Optional.of(2.toUByte()) to Optional.empty(),
                            Optional.empty<UByte>() to Optional.of("a"),
                        ),
                    six = listOf(Optional.of(Color.RED), Optional.empty()),
                    seven = listOf(Optional.empty(), Optional.of(Shape.Circle(1u))),
                )
        assertEquals(listOf(Optional.empty(), Optional.of(2.toUByte())), values.three.keys.toList())
        assertEquals(values, OptionalValues.decode(values.encode()))
        assertEquals(values, OptionalValues.fromJson(values.toJson()))
    }

    /** Creates the values with empty lists and no options. */
    private fun empty(): OptionalValues =
        OptionalValues(
            one = listOf(),
            two = listOf(Optional.empty(), Optional.empty(), Optional.empty()),
            three = mapOf(),
            six = listOf(),
            seven = listOf(),
            eight = listOf(Optional.empty(), Optional.of(true)),
        )
}
