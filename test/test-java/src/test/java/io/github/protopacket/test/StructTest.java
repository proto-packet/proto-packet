package io.github.protopacket.test;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.github.protopacket.DecodeException;
import io.github.protopacket.json.JsonException;
import io.github.protopacket.types.ByteList;
import io.github.protopacket.types.Date;
import io.github.protopacket.types.Int128;
import io.github.protopacket.types.Nanotime;

import org.junit.jupiter.api.Test;

import structs.optional_fields.IntegerFields;
import structs.optional_fields.ListFields;
import structs.optional_fields.TimeFields;
import structs.plain.Vector;
import structs.sets.SetFields;

import java.util.HashMap;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;

/** Tests the generated structs. */
class StructTest {

    @Test
    void requiredFields() throws Exception {
        Vector vector = new Vector(1, 2, 3);
        assertEquals(2, vector.y());
        assertEquals(vector, Vector.decode(vector.encode()));
        assertEquals("{\"x\":1.0,\"y\":2.0,\"z\":3.0}", vector.toJson());
        assertEquals("Vector[x=1.0, y=2.0, z=3.0]", vector.toString());
        assertEquals(new Vector(1, 2, 4), vector.withZ(4));
    }

    @Test
    void floatsAreNormalized() {
        assertEquals(new Vector(0, 0, 0), new Vector(-0.0f, 0, 0));
        assertArrayEquals(new Vector(0, 0, 0).encode(), new Vector(-0.0f, 0, 0).encode());
        Vector nan = new Vector(Float.NaN, 0, 0);
        assertEquals(nan, new Vector(Float.intBitsToFloat(0x7FC0_0001), 0, 0));
        assertEquals("{\"x\":\"NaN\",\"y\":0.0,\"z\":0.0}", nan.toJson());
    }

    @Test
    void floatsHaveOneEncoding() {
        byte[] negativeZero = HexFormat.of().parseHex("000000800000000000000000");
        DecodeException error =
                assertThrows(DecodeException.class, () -> Vector.decode(negativeZero));
        assertEquals(DecodeException.Reason.INVALID_FLOAT, error.reason());
    }

    @Test
    void optionalNumbers() throws Exception {
        IntegerFields fields = new IntegerFields();
        assertFalse(fields.hasOne());
        assertEquals(Optional.empty(), fields.one());
        assertEquals(0, fields.oneOrDefault());
        fields.setOne((byte) 0xFF);
        assertTrue(fields.hasOne());
        assertEquals(Optional.of((byte) -1), fields.one());
        assertEquals("{\"one\":255}", fields.toJson());
        fields.setFive(Int128.parseUnsigned("340282366920938463463374607431768211455"));
        assertEquals(fields, IntegerFields.decode(fields.encode()));
        assertEquals(fields, IntegerFields.fromJson(fields.toJson()));
        assertEquals(new IntegerFields(), fields.withoutOne().withoutFive());
    }

    @Test
    void optionalTimes() throws Exception {
        TimeFields fields = new TimeFields().withOne(new Nanotime(-1)).withFour(new Date(19_000));
        assertEquals(-1, fields.oneNanos());
        assertEquals(Optional.of(new Date(19_000)), fields.four());
        assertFalse(fields.hasTwo());
        assertEquals(fields, TimeFields.decode(fields.encode()));
    }

    @Test
    void absentFieldsAreBeforePresentOnes() {
        IntegerFields absent = new IntegerFields();
        IntegerFields present = new IntegerFields().withOne((byte) 0);
        assertTrue(absent.compareTo(present) < 0);
        assertTrue(present.compareTo(new IntegerFields().withOne((byte) 1)) < 0);
    }

    @Test
    void collectionsAreCopied() {
        ListFields fields = new ListFields().withOne(ByteList.of((byte) 1, (byte) 2, (byte) 3));
        assertThrows(IllegalArgumentException.class, () -> fields.setOne(ByteList.of((byte) 1)));
        Map<String, Byte> map = new HashMap<>(Map.of("b", (byte) 2, "a", (byte) 1));
        fields.setThree(map);
        map.clear();
        assertEquals(List.of("a", "b"), List.copyOf(fields.three().orElseThrow().keySet()));
        assertThrows(
                UnsupportedOperationException.class,
                () -> fields.three().orElseThrow().put("c", (byte) 3));
    }

    @Test
    void setsAreInTheOrderOfTheirType() throws Exception {
        SetFields fields = SetFields.fromJson(emptySets());
        fields.setOne(Set.of(3, -1, 2));
        assertEquals(List.of(2, 3, -1), List.copyOf(fields.one()));
        assertEquals(fields, SetFields.decode(fields.encode()));
    }

    @Test
    void jsonOfRequiredFields() {
        assertThrows(JsonException.class, () -> Vector.fromJson("{\"x\":1,\"y\":2}"));
        assertThrows(JsonException.class, () -> Vector.fromJson("{\"x\":1,\"y\":2,\"z\":null}"));
        assertThrows(
                JsonException.class, () -> Vector.fromJson("{\"x\":1,\"x\":1,\"y\":2,\"z\":3}"));
    }

    @Test
    void jsonOfOptionalFields() throws Exception {
        assertEquals(new IntegerFields(), IntegerFields.fromJson("{\"one\":null,\"other\":[1]}"));
        assertNotEquals(new IntegerFields(), IntegerFields.fromJson("{\"one\":0}"));
    }

    @Test
    void jsonArrayOfFields() throws Exception {
        assertEquals(new Vector(1, 2, 3), Vector.fromJson("[1, 2, 3]"));
        assertThrows(JsonException.class, () -> Vector.fromJson("[1, 2]"));
        assertThrows(JsonException.class, () -> Vector.fromJson("[1, 2, 3, 4]"));
        assertThrows(JsonException.class, () -> Vector.fromJson("[1, 2, null]"));
        assertEquals(
                new IntegerFields().withOne((byte) 1),
                IntegerFields.fromJson(
                        "[1, null, null, null, null, null, null, null, null, null]"));
    }

    /**
     * Gets the JSON of a {@link SetFields} with every set empty.
     *
     * @return the JSON text
     */
    private static String emptySets() {
        return "{\"one\":[],\"two\":[],\"three\":[],\"four\":[],\"five\":[],\"seven\":[],"
                + "\"eight\":[]}";
    }
}
