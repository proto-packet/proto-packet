package io.github.protopacket.test;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.DynamicTest.dynamicTest;

import io.github.protopacket.DecodeException;
import io.github.protopacket.EncodeException;
import io.github.protopacket.Packet;
import io.github.protopacket.json.JsonException;
import io.github.protopacket.test.Vectors.Functions;
import io.github.protopacket.test.Vectors.InvalidVector;
import io.github.protopacket.test.Vectors.JsonVector;
import io.github.protopacket.test.Vectors.Vector;

import org.junit.jupiter.api.DynamicTest;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.TestFactory;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Stream;

/** Tests the generated types on the test vectors of every language. */
class VectorTest {

    /** The functions of the types of the vectors, by their names. */
    private final Map<String, Functions> functions = new HashMap<>();

    /**
     * Gets the functions of the type of the {@code vector}.
     *
     * @param vector the vector
     * @return the functions
     */
    private Functions functions(Vector vector) throws ReflectiveOperationException {
        return functions(vector.type());
    }

    /**
     * Gets the functions of the type with the schema {@code name}.
     *
     * @param name the full name of the type in the schema
     * @return the functions
     */
    private Functions functions(String name) throws ReflectiveOperationException {
        Functions found = this.functions.get(name);
        if (found == null) {
            found = new Functions(name);
            this.functions.put(name, found);
        }
        return found;
    }

    @Test
    void everyLineIsAVector() throws Exception {
        assertFalse(Vectors.all().isEmpty());
    }

    /**
     * Decodes each vector to the value, which writes the JSON and encodes to the bytes, and reads
     * the JSON to the value.
     */
    @TestFactory
    Stream<DynamicTest> vectors() throws Exception {
        return Vectors.all().stream()
                .map(
                        (Vector vector) ->
                                dynamicTest(
                                        vector.toString(),
                                        () -> {
                                            Functions functions = functions(vector);
                                            Packet value = functions.decode(vector.bytes());
                                            assertEquals(vector.json(), value.toJson());
                                            assertEquals(
                                                    vector.hex(),
                                                    Vectors.HEX.formatHex(value.encode()));
                                            Packet read = functions.fromJson(vector.json());
                                            assertEquals(
                                                    vector.hex(),
                                                    Vectors.HEX.formatHex(read.encode()));
                                            assertEquals(value, read);
                                            assertEquals(value.hashCode(), read.hashCode());
                                            assertEquals(vector.json(), read.toJson());
                                        }));
    }

    /**
     * Checks that each vector is the only encoding of its value: every flipped bit, every shorter
     * prefix and one appended {@code 0} byte fails to decode, or decodes to a value that encodes to
     * exactly the changed bytes.
     */
    @TestFactory
    Stream<DynamicTest> oneEncoding() throws Exception {
        return Vectors.all().stream()
                .map(
                        (Vector vector) ->
                                dynamicTest(
                                        vector.toString(),
                                        () -> {
                                            Functions functions = functions(vector);
                                            for (byte[] changed : changes(vector.bytes())) {
                                                Packet decoded;
                                                try {
                                                    decoded = functions.decode(changed);
                                                } catch (DecodeException error) {
                                                    continue;
                                                }
                                                assertArrayEquals(
                                                        changed,
                                                        decoded.encode(),
                                                        decoded.toString());
                                            }
                                        }));
    }

    /**
     * Checks that the type and its ref reject each invalid vector, with the reason of the vector.
     */
    @TestFactory
    Stream<DynamicTest> invalidVectors() throws Exception {
        assertFalse(Vectors.invalid().isEmpty());
        return Vectors.invalid().stream()
                .map(
                        (InvalidVector vector) ->
                                dynamicTest(
                                        vector.toString(),
                                        () -> {
                                            byte[] bytes = vector.bytes();
                                            DecodeException decoded =
                                                    assertThrows(
                                                            DecodeException.class,
                                                            () ->
                                                                    functions(vector.type())
                                                                            .decode(bytes));
                                            assertEquals(vector.reason(), decoded.reason());
                                            Forms forms = Forms.of(vector.type());
                                            DecodeException checked =
                                                    assertThrows(
                                                            DecodeException.class,
                                                            () ->
                                                                    forms.ref(
                                                                            bytes,
                                                                            0,
                                                                            bytes.length));
                                            assertEquals(vector.reason(), checked.reason());
                                        }));
    }

    /** Reads the text of each JSON vector to its bytes, or checks that one has no other. */
    @TestFactory
    Stream<DynamicTest> jsonVectors() throws Exception {
        assertFalse(Vectors.json().isEmpty());
        return Vectors.json().stream()
                .map(
                        (JsonVector vector) ->
                                dynamicTest(
                                        vector.toString(),
                                        () -> {
                                            Functions functions = functions(vector.type());
                                            if (vector.json() == null) {
                                                Packet value =
                                                        functions.decode(
                                                                Vectors.HEX.parseHex(vector.hex()));
                                                EncodeException error =
                                                        assertThrows(
                                                                EncodeException.class,
                                                                value::toJson);
                                                assertEquals(
                                                        EncodeException.Reason.TOO_LARGE,
                                                        error.reason());
                                                return;
                                            }
                                            if (vector.hex() == null) {
                                                assertThrows(
                                                        JsonException.class,
                                                        () -> functions.fromJson(vector.json()));
                                                return;
                                            }
                                            Packet read = functions.fromJson(vector.json());
                                            assertEquals(
                                                    vector.hex(),
                                                    Vectors.HEX.formatHex(read.encode()));
                                        }));
    }

    /**
     * Checks that each message and variant is ordered by its bytes, without being written: against
     * the decoded changes of its vector and every vector of its type.
     */
    @TestFactory
    Stream<DynamicTest> byteOrder() throws Exception {
        List<Vector> vectors = Vectors.all();
        return vectors.stream()
                .filter(Vectors::isByteOrdered)
                .map(
                        (Vector vector) ->
                                dynamicTest(
                                        vector.toString(),
                                        () -> {
                                            Functions functions = functions(vector);
                                            Packet value = functions.decode(vector.bytes());
                                            List<byte[]> others = changes(vector.bytes());
                                            for (Vector other : vectors) {
                                                if (other.type().equals(vector.type())) {
                                                    others.add(other.bytes());
                                                }
                                            }
                                            for (byte[] bytes : others) {
                                                Packet other;
                                                try {
                                                    other = functions.decode(bytes);
                                                } catch (DecodeException error) {
                                                    continue;
                                                }
                                                assertEquals(
                                                        Integer.signum(
                                                                Arrays.compareUnsigned(
                                                                        vector.bytes(), bytes)),
                                                        Integer.signum(compare(value, other)),
                                                        Vectors.HEX.formatHex(bytes));
                                            }
                                        }));
    }

    /**
     * Compares two values of a generated type.
     *
     * @param a the first value
     * @param b the second value
     * @return the order of {@code a} to {@code b}
     */
    @SuppressWarnings("unchecked")
    private static int compare(Packet a, Packet b) {
        return ((Comparable<Packet>) a).compareTo(b);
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
}
