package io.github.protopacket.test;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.github.protopacket.DecodeException;
import io.github.protopacket.json.JsonException;
import io.github.protopacket.types.UnknownField;

import messages.tags.EdgeTags;
import messages.versions.VersionOne;
import messages.versions.VersionTwo;

import org.junit.jupiter.api.Test;

import structs.optional_fields.FloatFields;

import java.util.List;
import java.util.Optional;

/** Tests the generated messages. */
class MessageTest {

    @Test
    void absentFieldsHaveNoBytes() {
        assertArrayEquals(new byte[0], new VersionTwo().encode());
        assertEquals("{}", new VersionTwo().toJson());
    }

    @Test
    void unknownFieldsAreKept() throws Exception {
        VersionTwo two =
                new VersionTwo()
                        .withIsNew(true)
                        .withId(7)
                        .withScore(1.5f)
                        .withName("seven")
                        .withNotes(List.of("a", "b"));
        VersionOne one = VersionOne.decode(two.encode());
        assertEquals(Optional.of(7), one.id());
        assertEquals(
                List.of(1, 3, 5),
                one.unknownFields().stream().map(UnknownField::tagNumber).toList());
        assertArrayEquals(two.encode(), one.encode());
        assertEquals(two, VersionTwo.decode(one.encode()));
        assertEquals(one, VersionOne.fromJson(one.toJson()));
        assertArrayEquals(two.encode(), VersionOne.fromJson(one.toJson()).encode());

        one.dropUnknownFields();
        assertEquals(List.of(), one.unknownFields());
        assertEquals(new VersionTwo().withId(7).withName("seven"), VersionTwo.decode(one.encode()));
    }

    @Test
    void fieldsByTagNumber() throws Exception {
        VersionOne one = new VersionOne().withId(7);
        String bytes = java.util.Base64.getEncoder().encodeToString(new byte[] {7, 0, 0, 0});
        assertEquals(one, VersionOne.fromJson("{\"2\":\"" + bytes + "\"}"));
        assertThrows(
                JsonException.class,
                () -> VersionOne.fromJson("{\"id\":7,\"2\":\"" + bytes + "\"}"));
        assertEquals(new VersionOne(), VersionOne.fromJson("{\"02\":\"\",\"65536\":1}"));
    }

    @Test
    void highTags() throws Exception {
        EdgeTags tags = new EdgeTags().withMax(9);
        assertTrue(tags.hasMax());
        assertFalse(tags.hasMin());
        assertEquals(tags, EdgeTags.decode(tags.encode()));
        assertEquals(tags, EdgeTags.fromJson(tags.toJson()));
    }

    @Test
    void orderIsTheOrderOfTheBytes() {
        assertTrue(new VersionOne().compareTo(new VersionOne().withId(0)) < 0);
        assertEquals(0, new VersionOne().withId(1).compareTo(new VersionOne().withId(1)));
    }

    @Test
    void hardeningChecks() {
        // impossible highCount > 65471 fails with INVALID_MESSAGE even on short input
        byte[] impossibleHigh = new byte[] {(byte) 0xFF, (byte) 0xFF, 0, 0, 0, 0, 0, 0, 0, 0};
        DecodeException error =
                assertThrows(DecodeException.class, () -> VersionOne.decode(impossibleHigh));
        assertEquals(DecodeException.Reason.INVALID_MESSAGE, error.reason());

        // duplicate null optional fields are rejected in messages and structs
        String encodedId = java.util.Base64.getEncoder().encodeToString(new byte[] {7, 0, 0, 0});
        for (String json :
                List.of(
                        "{\"id\":1,\"id\":null}",
                        "{\"id\":null,\"id\":1}",
                        "{\"id\":null,\"id\":null}",
                        "{\"id\":null,\"2\":\"" + encodedId + "\"}",
                        "{\"2\":\"" + encodedId + "\",\"id\":null}",
                        "{\"9\":\"AQ==\",\"9\":\"AQ==\"}")) {
            assertThrows(JsonException.class, () -> VersionOne.fromJson(json), json);
        }
        for (String json :
                List.of(
                        "{\"one\":1.0,\"one\":null}",
                        "{\"one\":null,\"one\":1.0}",
                        "{\"one\":null,\"one\":null}")) {
            assertThrows(JsonException.class, () -> FloatFields.fromJson(json), json);
        }
    }
}
