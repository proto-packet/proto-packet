package io.github.protopacket.test;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.DynamicTest.dynamicTest;

import static java.nio.charset.StandardCharsets.UTF_8;

import io.github.protopacket.DecodeException;
import io.github.protopacket.MessageView;
import io.github.protopacket.MutableMessage;
import io.github.protopacket.Packet;
import io.github.protopacket.codec.MessageReader;
import io.github.protopacket.test.Vectors.Vector;
import io.github.protopacket.types.ByteList;
import io.github.protopacket.types.UnknownField;

import messages.nested.NamedFields;
import messages.nested.NamedFieldsBuf;
import messages.optional_fields.GeneralFields;
import messages.optional_fields.GeneralFieldsBuf;

import org.junit.jupiter.api.DynamicTest;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.TestFactory;

import java.lang.reflect.Method;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import java.util.TreeSet;

/** Tests the functions that get and drop the fields of any message by their tag numbers. */
class FieldsTest {

    /**
     * The fields that the messages are made of, in the order of their tag numbers.
     *
     * <p>The tag numbers are on both sides of 64, which is the last one that is a bit. Each type
     * has some of the fields, and the values of the others can be any bytes.
     */
    private static final List<UnknownField> FIELDS =
            List.of(
                    field(1, new byte[] {1, 0, 0, 0}),
                    field(2, new byte[] {2, 0, 0, 0}),
                    field(64, new byte[0]),
                    field(65, new byte[] {1, 2, 3}),
                    field(65_535, new byte[] {4, 0, 0, 0}));

    /** The tag numbers that are checked in every message, which has a few of them or none. */
    private static final List<Integer> TAG_NUMBERS =
            List.of(
                    Integer.MIN_VALUE,
                    -1,
                    0,
                    1,
                    2,
                    3,
                    4,
                    63,
                    64,
                    65,
                    66,
                    65_535,
                    65_536,
                    65_537,
                    65_601,
                    Integer.MAX_VALUE);

    @Test
    void someKnownFields() throws Exception {
        checkSubsets("messages.versions.VersionOne", Map.of(2, 2));
    }

    @Test
    void highKnownFields() throws Exception {
        checkSubsets("messages.tags.EdgeTags", Map.of(1, 1, 65_535, 4));
    }

    @Test
    void noKnownFields() throws Exception {
        checkSubsets("messages.empty.Empty", Map.of());
    }

    /** Checks the fields of each vector of a message, whose known ones are what the getters get. */
    @TestFactory
    List<DynamicTest> vectors() throws Exception {
        List<DynamicTest> tests = new ArrayList<>();
        for (Vector vector : Vectors.all()) {
            Forms forms = Forms.of(vector.type());
            if (forms.isMessage()) {
                tests.add(
                        dynamicTest(
                                vector.toString(),
                                () -> {
                                    List<UnknownField> fields = fields(vector.bytes());
                                    assertArrayEquals(vector.bytes(), message(fields));
                                    check(forms, fields, knownFields(forms, fields));
                                }));
            }
        }
        assertFalse(tests.isEmpty());
        return tests;
    }

    @Test
    void nestedMessages() throws Exception {
        // a message in a field keeps the fields it doesn't know
        UnknownField unknown = field(6, "unknown".getBytes(UTF_8));
        byte[] label = message(List.of(field(1, "text".getBytes(UTF_8)), unknown));
        byte[] bytes = message(List.of(field(3, label), unknown));
        byte[] expected = message(List.of(field(3, label)));

        NamedFields value = NamedFields.decode(bytes);
        value.dropUnknownFields();
        assertArrayEquals(expected, value.encode());
        assertEquals(List.of(unknown), value.three().orElseThrow().unknownFields());

        NamedFieldsBuf buf = NamedFieldsBuf.of(bytes);
        buf.dropUnknownFields();
        assertArrayEquals(expected, buf.encode());
        assertEquals(List.of(unknown), buf.three().orElseThrow().unknownFields());
    }

    @Test
    void emptyOptionalFields() throws Exception {
        // a field that is present and empty is present
        GeneralFields value = new GeneralFields().withOne(Optional.empty());
        GeneralFieldsBuf buf = GeneralFieldsBuf.from(value);
        assertEquals(Optional.empty(), buf.asRef().getField(1));
        for (MutableMessage<?> form : List.of(value, buf)) {
            assertEquals(Optional.empty(), form.getField(1));
            assertTrue(form.dropField(1));
            assertNull(form.getField(1));
            assertArrayEquals(new byte[0], Forms.encode(form));
        }
    }

    /**
     * Checks each message that has some of the {@code FIELDS}.
     *
     * @param name the full name of the type in the schema
     * @param known the values of the fields the type knows, by their tag numbers
     */
    private static void checkSubsets(String name, Map<Integer, Object> known) throws Exception {
        for (int present = 0; present < 1 << FIELDS.size(); present++) {
            List<UnknownField> fields = new ArrayList<>();
            for (int index = 0; index < FIELDS.size(); index++) {
                if ((present & 1 << index) != 0) {
                    fields.add(FIELDS.get(index));
                }
            }
            check(Forms.of(name), fields, known);
        }
    }

    /**
     * Checks that each form of a message gets and drops each field, and drops the unknown ones.
     *
     * @param forms the forms of the message
     * @param fields the fields of the message
     * @param known the values of the fields the type knows, by their tag numbers
     */
    private static void check(Forms forms, List<UnknownField> fields, Map<Integer, Object> known)
            throws Exception {
        byte[] bytes = message(fields);
        byte[] padded = Forms.padded(bytes);
        MessageView<?> ref = (MessageView<?>) forms.ref(padded, 3, 3 + bytes.length);

        Set<Integer> tagNumbers = new TreeSet<>(TAG_NUMBERS);
        fields.forEach((UnknownField field) -> tagNumbers.add(field.tagNumber()));
        for (int tagNumber : tagNumbers) {
            String path = forms.type.getSimpleName() + " " + fields + " " + tagNumber;
            Object expected = null;
            List<UnknownField> left = new ArrayList<>();
            for (UnknownField field : fields) {
                if (field.tagNumber() == tagNumber) {
                    expected = known.getOrDefault(tagNumber, field.value());
                } else {
                    left.add(field);
                }
            }

            MutableMessage<?> value = (MutableMessage<?>) forms.decode(bytes);
            MutableMessage<?> buf = (MutableMessage<?>) forms.buf(bytes);
            for (MessageView<?> form : List.of(value, ref, buf)) {
                assertField(expected, form.getField(tagNumber), path);
            }
            MessageView<?> before = (MessageView<?>) Forms.call(buf, "asRef");
            for (MutableMessage<?> form : List.of(value, buf)) {
                assertEquals(expected != null, form.dropField(tagNumber), path);
                assertArrayEquals(message(left), Forms.encode(form), path);
                assertNull(form.getField(tagNumber), path);
                assertFalse(form.dropField(tagNumber), path);
            }
            assertEquals(forms.decode(message(left)), value, path);
            assertArrayEquals(bytes, Forms.encode(before), path);
        }

        byte[] expected =
                message(
                        fields.stream()
                                .filter(
                                        (UnknownField field) ->
                                                known.containsKey(field.tagNumber()))
                                .toList());
        MutableMessage<?> value = (MutableMessage<?>) forms.decode(bytes);
        MutableMessage<?> buf = (MutableMessage<?>) forms.buf(bytes);
        for (MutableMessage<?> form : List.of(value, buf)) {
            form.dropUnknownFields();
            assertArrayEquals(expected, Forms.encode(form), fields.toString());
        }
        assertEquals(forms.decode(expected), value);
    }

    /**
     * Checks the value of a field.
     *
     * @param expected the native value, or {@code null} if the field is absent
     * @param actual the value of a form
     * @param path the path of the value, for the messages
     */
    private static void assertField(Object expected, Object actual, String path) throws Exception {
        if (expected == null) {
            assertNull(actual, path);
        } else {
            Forms.assertSameValue(expected, actual, path);
        }
    }

    /**
     * Gets the values of the fields the type knows, by their tag numbers.
     *
     * <p>The getter of a tag number is the one that has a value in a message with only that field.
     *
     * @param forms the forms of the message
     * @param fields the fields of the message
     * @return the native values
     */
    private static Map<Integer, Object> knownFields(Forms forms, List<UnknownField> fields)
            throws Exception {
        Packet value = forms.decode(message(fields));
        Map<Integer, Object> known = new HashMap<>();
        for (UnknownField field : fields) {
            Packet single = forms.decode(message(List.of(field)));
            for (Method getter : Forms.getters(forms.view)) {
                String name = getter.getName();
                if (name.matches("has[A-Z].*") && (boolean) getter.invoke(single)) {
                    known.put(
                            field.tagNumber(), forms.field(value, name.substring(3)).orElseThrow());
                }
            }
        }
        return known;
    }

    /**
     * Gets the fields of an encoded message.
     *
     * @param bytes the bytes
     * @return the fields, in the order of their tag numbers
     */
    private static List<UnknownField> fields(byte[] bytes) throws DecodeException {
        List<UnknownField> fields = new ArrayList<>();
        MessageReader reader = new MessageReader(bytes, 0, bytes.length);
        while (reader.next()) {
            ByteList value = ByteList.copyOf(bytes, reader.start(), reader.end());
            fields.add(new UnknownField(reader.tagNumber(), value));
        }
        return fields;
    }

    /**
     * Creates a field.
     *
     * @param tagNumber the tag number
     * @param value the encoded value
     * @return the field
     */
    private static UnknownField field(int tagNumber, byte[] value) {
        return new UnknownField(tagNumber, ByteList.of(value));
    }

    /**
     * Encodes a message, without the runtime.
     *
     * @param fields the fields, in the order of their tag numbers
     * @return the bytes
     */
    private static byte[] message(List<UnknownField> fields) {
        if (fields.isEmpty()) {
            return new byte[0];
        }
        long bits = 0;
        List<Integer> high = new ArrayList<>();
        int size = 0;
        for (UnknownField field : fields) {
            if (field.tagNumber() <= 64) {
                bits |= 1L << (field.tagNumber() - 1);
            } else {
                high.add(field.tagNumber());
            }
            size += field.value().size();
        }

        int end = 4 * (fields.size() - 1);
        ByteBuffer bytes = ByteBuffer.allocate(10 + 2 * high.size() + end + size);
        bytes.order(ByteOrder.LITTLE_ENDIAN).putShort((short) high.size()).putLong(bits);
        high.forEach((Integer tagNumber) -> bytes.putShort(tagNumber.shortValue()));
        for (UnknownField field : fields.subList(0, fields.size() - 1)) {
            end += field.value().size();
            bytes.putInt(end);
        }
        fields.forEach((UnknownField field) -> bytes.put(field.value().toByteArray()));
        return bytes.array();
    }
}
