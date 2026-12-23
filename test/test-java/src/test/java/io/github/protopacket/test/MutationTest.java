package io.github.protopacket.test;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;

import io.github.protopacket.DecodeException;
import io.github.protopacket.Packet;
import io.github.protopacket.json.JsonException;
import io.github.protopacket.test.Vectors.Functions;
import io.github.protopacket.test.Vectors.Vector;

import org.junit.jupiter.api.Test;

import java.util.HashMap;
import java.util.Map;
import java.util.Random;

/**
 * Tests random changes of the vectors.
 *
 * <p>Changed bytes fail to decode with a {@link DecodeException} only, or decode to a value that
 * encodes to exactly them. Changed JSON fails with a {@link JsonException} only, or reads a value
 * whose JSON reads the same value.
 */
class MutationTest {

    /** The changes of each vector. */
    private static final int CHANGES = 200;

    @Test
    void randomChanges() throws Exception {
        Random random = new Random(7);
        Map<String, Functions> functions = new HashMap<>();
        for (Vector vector : Vectors.all()) {
            Functions found = functions.get(vector.type());
            if (found == null) {
                found = new Functions(vector.type());
                functions.put(vector.type(), found);
            }
            byte[] bytes = vector.bytes();
            for (int change = 0; change < CHANGES; change++) {
                byte[] changed = change(random, bytes);
                Packet decoded;
                try {
                    decoded = found.decode(changed);
                } catch (DecodeException error) {
                    continue;
                }
                assertArrayEquals(changed, decoded.encode(), vector + " " + decoded);
            }
        }
    }

    @Test
    void randomJsonChanges() throws Exception {
        Random random = new Random(7);
        Map<String, Functions> functions = new HashMap<>();
        for (Vector vector : Vectors.all()) {
            Functions found = functions.get(vector.type());
            if (found == null) {
                found = new Functions(vector.type());
                functions.put(vector.type(), found);
            }
            for (int change = 0; change < CHANGES; change++) {
                String changed = change(random, vector.json());
                Packet read;
                try {
                    read = found.fromJson(changed);
                } catch (JsonException error) {
                    continue;
                }
                assertEquals(read, found.fromJson(read.toJson()), vector + " " + changed);
            }
        }
    }

    /**
     * Changes a random character of the {@code json} to one of the characters of JSON.
     *
     * @param random the random numbers
     * @param json the JSON text
     * @return the changed text
     */
    private static String change(Random random, String json) {
        String characters = "{}[]\",:0123456789-.eE nulltrfa\\AZ";
        StringBuilder changed = new StringBuilder(json);
        int index = random.nextInt(json.length());
        switch (random.nextInt(3)) {
            case 0 ->
                    changed.setCharAt(
                            index, characters.charAt(random.nextInt(characters.length())));
            case 1 -> changed.deleteCharAt(index);
            default ->
                    changed.insert(index, characters.charAt(random.nextInt(characters.length())));
        }
        return changed.toString();
    }

    /**
     * Changes a few random bytes of the {@code bytes}, and maybe cuts or extends them.
     *
     * @param random the random numbers
     * @param bytes the bytes
     * @return the changed bytes
     */
    private static byte[] change(Random random, byte[] bytes) {
        int length = Math.max(0, bytes.length + random.nextInt(9) - 4);
        byte[] changed = new byte[length];
        System.arraycopy(bytes, 0, changed, 0, Math.min(length, bytes.length));
        if (length == 0) {
            return changed;
        }
        for (int count = 1 + random.nextInt(3); count > 0; count--) {
            changed[random.nextInt(length)] = (byte) random.nextInt(256);
        }
        return changed;
    }
}
