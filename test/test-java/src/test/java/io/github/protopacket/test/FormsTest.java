package io.github.protopacket.test;

import static io.github.protopacket.test.Forms.call;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.DynamicTest.dynamicTest;

import io.github.protopacket.DecodeException;
import io.github.protopacket.Packet;
import io.github.protopacket.test.Vectors.Vector;

import org.junit.jupiter.api.DynamicTest;
import org.junit.jupiter.api.TestFactory;

import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.stream.Stream;

/** Tests the views, refs, bufs, muts and builders of the generated types on the test vectors. */
class FormsTest {

    /**
     * Checks each form of each vector: a ref, a buf and a mut of the bytes, and a builder of the
     * value, have the getters of the value and encode to the bytes.
     */
    @TestFactory
    Stream<DynamicTest> vectors() throws Exception {
        return Vectors.all().stream()
                .map((Vector vector) -> dynamicTest(vector.toString(), () -> check(vector)));
    }

    /**
     * Checks each form of the {@code vector}.
     *
     * @param vector the vector
     */
    private static void check(Vector vector) throws Exception {
        Forms forms = Forms.of(vector.type());
        byte[] bytes = vector.bytes();
        Packet value = forms.decode(bytes);
        Forms.assertEncodes(bytes, value);

        byte[] padded = Forms.padded(bytes);
        Object ref = forms.ref(padded, 3, 3 + bytes.length);
        checkForm(value, ref, bytes);
        assertEquals(value, call(ref, "decode"));
        checkForm(value, call(ref, "toBuf"), bytes);

        byte[] copied = bytes.clone();
        Object buf = forms.buf(copied);
        Arrays.fill(copied, (byte) 0x5A);
        checkForm(value, buf, bytes);
        assertEquals(value, call(buf, "decode"));
        checkForm(value, call(buf, "asRef"), bytes);
        checkForm(value, forms.bufFrom(value), bytes);
        checkForm(value, forms.bufFrom(ref), bytes);
        checkForm(value, forms.bufFrom(buf), bytes);

        Object builder = Forms.builder(value);
        assertArrayEquals(bytes, (byte[]) call(builder, "encode"));
        Forms.assertEncodes(bytes, builder);
        checkForm(value, forms.bufFrom(builder), bytes);

        if (forms.mut != null) {
            Object mut = forms.mut(padded, 3, 3 + bytes.length);
            checkForm(value, mut, bytes);
            assertEquals(value, call(mut, "decode"));
        }
    }

    /**
     * Checks that a {@code form} has the getters of the {@code value}, and encodes to the {@code
     * bytes}.
     *
     * @param value the native value
     * @param form the form
     * @param bytes the encoding of the value
     */
    private static void checkForm(Packet value, Object form, byte[] bytes) throws Exception {
        Forms.assertSameValue(value, form, form.getClass().getSimpleName());
        assertArrayEquals(bytes, (byte[]) call(form, "encode"));
        assertEquals(bytes.length, call(form, "encodedLength"));
        Forms.assertEncodes(bytes, form);
    }

    /**
     * Checks that a ref, a buf and a mut accept exactly the changes of each vector the native type
     * decodes: every flipped bit, every shorter prefix and one appended {@code 0} byte.
     */
    @TestFactory
    Stream<DynamicTest> oneEncoding() throws Exception {
        return Vectors.all().stream()
                .map(
                        (Vector vector) ->
                                dynamicTest(
                                        vector.toString(),
                                        () -> {
                                            Forms forms = Forms.of(vector.type());
                                            for (byte[] changed : changes(vector.bytes())) {
                                                checkChange(forms, changed);
                                            }
                                        }));
    }

    /**
     * Checks that the forms accept the {@code changed} bytes iff the native type decodes them.
     *
     * @param forms the forms
     * @param changed the changed bytes
     */
    private static void checkChange(Forms forms, byte[] changed) throws Exception {
        Packet decoded;
        try {
            decoded = forms.decode(changed);
        } catch (DecodeException error) {
            byte[] padded = Forms.padded(changed);
            assertRejects(() -> forms.ref(padded, 3, 3 + changed.length), changed);
            assertRejects(() -> forms.buf(changed), changed);
            if (forms.mut != null) {
                assertRejects(() -> forms.mut(padded, 3, 3 + changed.length), changed);
            }
            return;
        }
        byte[] padded = Forms.padded(changed);
        checkForm(decoded, forms.ref(padded, 3, 3 + changed.length), changed);
        checkForm(decoded, forms.buf(changed), changed);
        if (forms.mut != null) {
            checkForm(decoded, forms.mut(padded, 3, 3 + changed.length), changed);
        }
    }

    /** A creation of a form, which can fail to decode. */
    private interface Creation {

        /**
         * Creates the form.
         *
         * @return the form
         */
        Object create() throws DecodeException;
    }

    /**
     * Checks that the {@code creation} fails with a {@link DecodeException}.
     *
     * @param creation the creation
     * @param changed the bytes, for the message
     */
    private static void assertRejects(Creation creation, byte[] changed) {
        try {
            Object form = creation.create();
            throw new AssertionError(Vectors.HEX.formatHex(changed) + " made " + form);
        } catch (DecodeException expected) {
            // the native type rejects the bytes too
        }
    }

    /**
     * Gets the changes of the {@code bytes}: every flipped bit, every shorter prefix and one
     * appended {@code 0} byte.
     *
     * @param bytes the bytes
     * @return the changed bytes
     */
    private static List<byte[]> changes(byte[] bytes) {
        List<byte[]> changes = new ArrayList<>();
        for (int offset = 0; offset < bytes.length; offset++) {
            for (int bit = 0; bit < 8; bit++) {
                byte[] changed = bytes.clone();
                changed[offset] ^= (byte) (1 << bit);
                changes.add(changed);
            }
            changes.add(Arrays.copyOf(bytes, offset));
        }
        changes.add(Arrays.copyOf(bytes, bytes.length + 1));
        return changes;
    }

    /**
     * Checks each setter of a buf and a mut: for each pair of vectors of a type, each field of the
     * first is set to the field of the second, or cleared if it is absent, as the native value is.
     */
    @TestFactory
    Stream<DynamicTest> setters() throws Exception {
        Map<String, List<Vector>> types = new LinkedHashMap<>();
        for (Vector vector : Vectors.all()) {
            types.computeIfAbsent(vector.type(), (String type) -> new ArrayList<>()).add(vector);
        }
        return types.entrySet().stream()
                .map(
                        (Map.Entry<String, List<Vector>> type) ->
                                dynamicTest(
                                        type.getKey(),
                                        () -> {
                                            Forms forms = Forms.of(type.getKey());
                                            for (Vector first : type.getValue()) {
                                                for (Vector second : type.getValue()) {
                                                    checkSetters(forms, first, second);
                                                }
                                            }
                                        }));
    }

    /**
     * Sets each field of the {@code first} vector to the field of the {@code second}.
     *
     * @param forms the forms
     * @param first the vector that is changed
     * @param second the vector of the fields
     */
    private static void checkSetters(Forms forms, Vector first, Vector second) throws Exception {
        Packet value = forms.decode(second.bytes());
        if (value.getClass().isRecord()) {
            checkCaseSetter(forms, first, value);
            return;
        }
        for (Method setter : forms.buf.getMethods()) {
            if (!setter.getName().startsWith("set")
                    || setter.getParameterCount() != 1
                    || Modifier.isStatic(setter.getModifiers())) {
                continue;
            }
            String upper = setter.getName().substring(3);
            Optional<Object> field = forms.field(value, upper);
            Packet expected = forms.decode(first.bytes());
            Object buf = forms.buf(first.bytes());
            byte[] padded = Forms.padded(first.bytes());
            Object mut = forms.mut == null ? null : forms.mut(padded, 3, padded.length - 2);
            boolean isMut = mut != null && hasSetter(forms.mut, upper);
            if (field.isPresent()) {
                Forms.call(expected, "set" + upper, field.get());
                Forms.invoke(setter, buf, field.get());
                if (isMut) {
                    Forms.call(mut, "set" + upper, field.get());
                }
            } else {
                Forms.call(expected, "clear" + upper);
                Forms.call(buf, "clear" + upper);
                if (isMut) {
                    Forms.call(mut, "clear" + upper);
                }
            }
            String message = first + " " + setter.getName() + " " + second;
            byte[] bytes = expected.encode();
            assertArrayEquals(bytes, (byte[]) call(buf, "encode"), message);
            checkForm(expected, buf, bytes);
            if (isMut) {
                checkForm(expected, mut, bytes);
                assertArrayEquals(Forms.padded(bytes), padded, message);
            }
        }
    }

    /**
     * Checks if the {@code form} has a setter of the field whose functions have the {@code upper}
     * name.
     *
     * @param form the form
     * @param upper the name of the field with its first letter uppercase
     * @return whether it has one
     */
    private static boolean hasSetter(Class<?> form, String upper) {
        for (Method method : form.getMethods()) {
            if (method.getName().equals("set" + upper)) {
                return true;
            }
        }
        return false;
    }

    /**
     * Sets a buf of the {@code first} vector to the case of the {@code value}.
     *
     * @param forms the forms of the variant
     * @param first the vector that is changed
     * @param value the case
     */
    private static void checkCaseSetter(Forms forms, Vector first, Packet value) throws Exception {
        String name = value.getClass().getSimpleName();
        if (name.equals("Unrecognized")) {
            return;
        }
        String stripped = name.endsWith("_") ? name.substring(0, name.length() - 1) : name;
        Method setter = null;
        for (Method method : forms.buf.getMethods()) {
            if (method.getName().equals("set" + stripped)) {
                setter = method;
            }
        }
        assertNotNull(setter, name);
        Object buf = forms.buf(first.bytes());
        if (setter.getParameterCount() == 0) {
            Forms.invoke(setter, buf);
        } else {
            Forms.invoke(setter, buf, call(value, "value"));
        }
        checkForm(value, buf, value.encode());
    }
}
