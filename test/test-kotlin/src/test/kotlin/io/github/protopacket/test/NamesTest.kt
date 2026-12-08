package io.github.protopacket.test

import deprecated.Keyword
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test
import renames.Coords
import renames.Value
import structs.names.ClearNames
import structs.names.KeywordNames

/** Tests the names of the generated code. */
class NamesTest {

    @Test
    fun namesThatWouldHideAPackageAreEscaped() {
        val keyword = Keyword(deprecated_ = true)
        assertEquals("""{"deprecated":true}""", keyword.toJson())
        assertEquals(keyword, Keyword.fromJson(keyword.toJson()))
    }

    @Test
    fun namesOfOtherLanguagesAreKept() {
        val option = KeywordNames(option = 1)
        assertEquals("""{"option":1}""", option.toJson())
        val names = ClearNames(name = 1, clearName = 2)
        assertEquals(names, ClearNames.fromJson("""{"name":1,"clear_name":2}"""))
    }

    @Test
    fun renamesOfOtherLanguagesAreIgnored() {
        val coords = Coords(x = 1, y = 2, setY = 3)
        assertEquals("""{"x":1,"y":2,"set_y":3}""", coords.toJson())
    }

    @Test
    fun casesNamedLikeGeneratedTypesAreEscaped() {
        val value: Value = Value.Unrecognized_(7)
        assertEquals("""{"Unrecognized":7}""", value.toJson())
        assertEquals(value, Value.fromJson(value.toJson()))
        assertEquals(value, Value.decode(value.encode()))
    }
}
