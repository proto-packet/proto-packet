package io.github.protopacket.test

import io.github.protopacket.MutableMessage
import io.github.protopacket.service.Format
import io.github.protopacket.service.ServiceErrorReason
import io.github.protopacket.service.ServiceException
import io.github.protopacket.test.hidden.CODEC_
import io.github.protopacket.test.hidden.Companion_
import io.github.protopacket.test.hidden.Holder
import io.github.protopacket.test.hidden.HolderBuf
import io.github.protopacket.test.hidden.Known_
import io.github.protopacket.test.hidden.Unrecognized_
import io.github.protopacket.test.hidden.VIEWER_
import io.github.protopacket.test.renames.C
import io.github.protopacket.test.renames.Finder
import io.github.protopacket.test.renames.FinderService
import io.github.protopacket.test.renames.Int as Number
import io.github.protopacket.test.renames.Message
import io.github.protopacket.test.renames.MessageBuf
import io.github.protopacket.test.renames.Tone
import io.github.protopacket.test.renames.Value
import io.github.protopacket.test.renames.Vec3
import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertSame
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

/** Tests the renames and the escapes of the Kotlin code. */
class RenamesTest {

    @Test
    fun renamedStruct() {
        val coords = Vec3(first = 1u, when_ = 2u, copy_ = 3u, count = Number(fun_ = -4))
        assertEquals(1u, coords.first)
        assertEquals(-4, coords.count.fun_)
        assertEquals("""{"x":1,"when":2,"copy":3,"count":{"fun":-4}}""", coords.toJson())
        assertEquals(coords, Vec3.fromJson(coords.toJson()))
        assertEquals(coords, Vec3.decode(coords.encode()))
        assertEquals(Vec3(1u, 2u, 5u, Number(-4)), coords.copy(copy_ = 5u))
    }

    @Test
    fun renamedEnum() {
        assertSame(Tone.DEEP, Tone.fromJson("\"Dark\""))
        assertSame(Tone.CODEC_, Tone.fromTagNumber(2))
        assertEquals("\"Codec\"", Tone.CODEC_.toJson())
    }

    @Test
    fun renamedVariant() {
        assertEquals("""{"Number":7}""", Value.Count(7u).toJson())
        assertEquals(Value.String("a"), Value.fromJson("""{"String":"a"}"""))
        assertEquals(Value.Companion_(1u), Value.decode(Value.Companion_(1u).encode()))
        assertSame(Value.Unrecognized_, Value.fromJson("\"Unrecognized\""))
        assertEquals(
            Value.Unrecognized(5, io.github.protopacket.types.ByteList.of()),
            Value.decode(byteArrayOf(5, 0)),
        )
    }

    @Test
    fun fieldsNamedLikeTheFunctionsOfAMessage() {
        val message =
            Message(
                getField_ = 1u,
                dropField_ = 2u,
                dropUnknownFields_ = 3u,
                tagNumber = 4u,
                field = 5u,
            )
        assertEquals(
            """{"get_field":1,"drop_field":2,"drop_unknown_fields":3,"tag_number":4,"field":5}""",
            message.toJson(),
        )
        assertEquals(message, Message.fromJson(message.toJson()))

        val buf: MutableMessage<Message> = MessageBuf.from(message)
        for (tagNumber in 1..5) {
            assertEquals(tagNumber.toUInt(), message.getField(tagNumber))
            assertNull(message.dropField(tagNumber).getField(tagNumber))
            assertEquals(tagNumber.toUInt(), buf.getField(tagNumber))
            assertTrue(buf.dropField(tagNumber))
            assertNull(buf.getField(tagNumber))
        }
    }

    @Test
    fun typesNamedLikeTheMembersOfATypeAreEscaped() {
        val codec = CODEC_(x = 1u, writer = "a")
        val viewer = VIEWER_(x = 2u)
        val companion = Companion_(x = 3u)
        val holder =
            Holder(
                codec = codec,
                viewer = viewer,
                known = Known_.ONE,
                unrecognized = Unrecognized_.CODEC_(codec),
                codecs = listOf(codec),
                viewers = mapOf("b" to viewer),
                companion = companion,
                companions = listOf(companion),
                writer = "c",
            )
        assertEquals(holder, Holder.decode(holder.encode()))
        assertEquals(holder, Holder.fromJson(holder.toJson()))
        assertEquals(
            """{"codec":{"x":1,"writer":"a"},"viewer":{"x":2},"known":"One",""" +
                """"unrecognized":{"CODEC":{"x":1,"writer":"a"}},""" +
                """"codecs":[{"x":1,"writer":"a"}],"viewers":{"b":{"x":2}},""" +
                """"companion":{"x":3},"companions":[{"x":3}],"writer":"c"}""",
            holder.toJson(),
        )

        val buf = HolderBuf.from(holder)
        buf.setWriter("def")
        assertEquals(holder.copy(writer = "def"), Holder.decode(buf.encode()))
    }

    @Test
    fun renamedService() {
        val finder: Finder<Void?> =
            object : Finder<Void?> {
                override fun locate(context: Void?, request: Vec3): Vec3 =
                    request.copy(first = request.first + 1u)

                override fun fun_(context: Void?, request: Number): Number =
                    Number(request.fun_ + 1)

                override fun wait_(context: Void?, request: ULong): ULong = request + 2u

                override fun mark(context: Void?, request: C): C = C((request.value + 3u).toUByte())
            }

        // the service and its calls keep their schema names
        val service = FinderService(finder)
        assertEquals("renames.Locator", service.name())
        assertEquals(listOf("find", "fun", "wait", "mark"), service.calls())
        val request: ByteArray = """{"x":1,"when":2,"copy":3,"count":{"fun":4}}""".toByteArray()
        assertEquals(
            """{"x":2,"when":2,"copy":3,"count":{"fun":4}}""",
            String(service.handle(null, "find", Format.JSON, request)),
        )
        assertEquals(
            """{"fun":6}""",
            String(service.handle(null, "fun", Format.JSON, """{"fun":5}""".toByteArray())),
        )
        assertArrayEquals(
            byteArrayOf(3, 0, 0, 0, 0, 0, 0, 0),
            service.handle(null, "wait", Format.BINARY, byteArrayOf(1, 0, 0, 0, 0, 0, 0, 0)),
        )
        val error: ServiceException =
            assertThrows(ServiceException::class.java) {
                service.handle(null, "locate", Format.JSON, request)
            }
        assertEquals(ServiceErrorReason.NOT_FOUND, error.reason())

        // a type named like the type of the context is named in full by the service
        assertArrayEquals(
            byteArrayOf(4),
            service.handle(null, "mark", Format.BINARY, byteArrayOf(1)),
        )
    }
}
