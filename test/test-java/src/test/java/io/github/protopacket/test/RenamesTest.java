package io.github.protopacket.test;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import static java.nio.charset.StandardCharsets.UTF_8;

import io.github.protopacket.MutableMessage;
import io.github.protopacket.service.Format;
import io.github.protopacket.service.ServiceErrorReason;
import io.github.protopacket.service.ServiceException;
import io.github.protopacket.test.hidden.CODEC_;
import io.github.protopacket.test.hidden.CODEC_Buf;
import io.github.protopacket.test.hidden.Holder;
import io.github.protopacket.test.hidden.HolderBuf;
import io.github.protopacket.test.hidden.Known_;
import io.github.protopacket.test.hidden.Unrecognized_;
import io.github.protopacket.test.hidden.VIEWER_;
import io.github.protopacket.test.renames.C;
import io.github.protopacket.test.renames.Finder;
import io.github.protopacket.test.renames.FinderService;
import io.github.protopacket.test.renames.Message;
import io.github.protopacket.test.renames.MessageBuf;
import io.github.protopacket.test.renames.Tone;
import io.github.protopacket.test.renames.Value;
import io.github.protopacket.test.renames.Vec3;

import org.junit.jupiter.api.Test;

import java.util.List;
import java.util.Map;

/** Tests the {@code java.name} renames and the escaped names, whose JSON keeps the schema names. */
class RenamesTest {

    @Test
    void renamedStruct() throws Exception {
        Vec3 coords = new Vec3(1, 2);
        assertEquals(1, coords.first());
        assertEquals(2, coords.default_());
        assertEquals("{\"x\":1,\"default\":2}", coords.toJson());
        assertEquals(coords, Vec3.fromJson(coords.toJson()));
    }

    @Test
    void renamedEnum() throws Exception {
        assertSame(Tone.DEEP, Tone.fromJson("\"Dark\""));
        assertSame(Tone.CODEC_, Tone.fromTagNumber(2));
        assertEquals("\"Codec\"", Tone.CODEC_.toJson());
    }

    @Test
    void renamedVariant() throws Exception {
        assertEquals("{\"Number\":7}", new Value.Count(7).toJson());
        assertEquals(new Value.String_("a"), Value.fromJson("{\"String\":\"a\"}"));
    }

    @Test
    void fieldsNamedLikeTheFunctionsOfAMessage() throws Exception {
        Message message =
                new Message()
                        .withGetField(1)
                        .withDropField(2)
                        .withDropUnknownFields(3)
                        .withTagNumber(4);
        assertEquals(1, message.getField_().orElseThrow());
        assertEquals(2, message.dropField_().orElseThrow());
        assertEquals(3, message.dropUnknownFields_().orElseThrow());
        assertEquals(
                "{\"get_field\":1,\"drop_field\":2,\"drop_unknown_fields\":3,\"tag_number\":4}",
                message.toJson());
        assertEquals(message, Message.fromJson(message.toJson()));

        for (MutableMessage<Message> form : List.of(message, MessageBuf.from(message))) {
            for (int tagNumber = 1; tagNumber <= 4; tagNumber++) {
                assertEquals(tagNumber, form.getField(tagNumber));
                assertTrue(form.dropField(tagNumber));
                assertNull(form.getField(tagNumber));
            }
        }
    }

    @Test
    void typesNamedLikeTheMembersOfATypeAreEscaped() throws Exception {
        CODEC_ codec = new CODEC_(1, "a");
        VIEWER_ viewer = new VIEWER_().withX(2);
        Holder holder =
                new Holder()
                        .withCodec(codec)
                        .withViewer(viewer)
                        .withKnown(Known_.ONE)
                        .withUnrecognized(new Unrecognized_.CODEC_(codec))
                        .withCodecs(List.of(codec))
                        .withViewers(Map.of("b", viewer));
        assertEquals(holder, Holder.decode(holder.encode()));
        assertEquals(holder, Holder.fromJson(holder.toJson()));
        assertEquals(
                "{\"codec\":{\"x\":1,\"writer\":\"a\"},\"viewer\":{\"x\":2},\"known\":\"One\","
                        + "\"unrecognized\":{\"CODEC\":{\"x\":1,\"writer\":\"a\"}},"
                        + "\"codecs\":[{\"x\":1,\"writer\":\"a\"}],\"viewers\":{\"b\":{\"x\":2}}}",
                holder.toJson());
    }

    @Test
    void aBufSetsAFieldNamedWriter() throws Exception {
        CODEC_Buf struct = CODEC_Buf.from(new CODEC_(1, "a"));
        struct.setWriter("bcd");
        assertEquals(new CODEC_(1, "bcd"), CODEC_.decode(struct.encode()));

        HolderBuf message = HolderBuf.from(new Holder());
        message.setWriter("bcd");
        assertEquals(new Holder().withWriter("bcd"), Holder.decode(message.encode()));
    }

    @Test
    void renamedService() throws Exception {
        Finder<Void> finder =
                new Finder<>() {
                    @Override
                    public Vec3 locate(Void context, Vec3 request) {
                        return request.withFirst(request.first() + 1);
                    }

                    @Override
                    public int default_(Void context, int request) {
                        return request + 1;
                    }

                    @Override
                    public long wait_(Void context, long request) {
                        return request + 2;
                    }

                    @Override
                    public C mark(Void context, C request) {
                        return new C((byte) (request.value() + 3));
                    }
                };

        // the service and its calls keep their schema names
        FinderService<Void> service = new FinderService<>(finder);
        assertEquals("renames.Locator", service.name());
        assertEquals(List.of("find", "default", "wait", "mark"), service.calls());
        byte[] request = "{\"x\":1,\"default\":2}".getBytes(UTF_8);
        byte[] response = service.handle(null, "find", Format.JSON, request);
        assertEquals("{\"x\":2,\"default\":2}", new String(response, UTF_8));
        byte[] number = {1, 0, 0, 0, 0, 0, 0, 0};
        assertArrayEquals(
                new byte[] {3, 0, 0, 0, 0, 0, 0, 0},
                service.handle(null, "wait", Format.BINARY, number));
        ServiceException error =
                assertThrows(
                        ServiceException.class,
                        () -> service.handle(null, "locate", Format.JSON, request));
        assertEquals(ServiceErrorReason.NOT_FOUND, error.reason());

        // a type named like the type of the context is named in full by the service
        assertArrayEquals(
                new byte[] {4}, service.handle(null, "mark", Format.BINARY, new byte[] {1}));
    }
}
