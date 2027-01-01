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
        val option = KeywordNames(option = 1u)
        assertEquals("""{"option":1}""", option.toJson())
        val names = ClearNames(name = 1u, clearName = 2u)
        assertEquals(names, ClearNames.fromJson("""{"name":1,"clear_name":2}"""))
    }

    @Test
    fun renamesOfOtherLanguagesAreIgnored() {
        val coords = Coords(x = 1u, y = 2u, setY = 3u)
        assertEquals("""{"x":1,"y":2,"set_y":3}""", coords.toJson())
    }

    @Test
    fun casesNamedLikeGeneratedTypesAreEscaped() {
        val value: Value = Value.Unrecognized_(7u)
        assertEquals("""{"Unrecognized":7}""", value.toJson())
        assertEquals(value, Value.fromJson(value.toJson()))
        assertEquals(value, Value.decode(value.encode()))
    }
}
