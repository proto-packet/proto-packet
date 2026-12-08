package io.github.protopacket.test;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertSame;

import io.github.protopacket.test.renames.Tone;
import io.github.protopacket.test.renames.Value;
import io.github.protopacket.test.renames.Vec3;

import org.junit.jupiter.api.Test;

/** Tests the {@code java.name} renames & the escaped names, whose JSON keeps the schema names. */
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
}
