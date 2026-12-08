package io.github.protopacket.test;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import enums.colors.Color;
import enums.colors.Level;

import io.github.protopacket.DecodeException;
import io.github.protopacket.json.JsonException;

import org.junit.jupiter.api.Test;

/** Tests the generated enums. */
class EnumTest {

    @Test
    void knownCases() throws Exception {
        assertSame(Color.RED, Color.fromTagNumber(1));
        assertSame(Color.Known.GREEN, Color.decode(new byte[] {2, 0}));
        assertEquals("Blue", Color.BLUE.caseName());
        assertTrue(Color.BLUE.isKnown());
        assertEquals("\"Max\"", Level.MAX.toJson());
    }

    @Test
    void unrecognizedCases() throws Exception {
        Color color = Color.fromTagNumber(9);
        assertEquals(new Color.Unrecognized(9), color);
        assertFalse(color.isKnown());
        assertEquals("9", color.toJson());
        assertEquals(color, Color.fromJson("9"));
        assertEquals(color, Color.decode(color.encode()));
        assertThrows(IllegalArgumentException.class, () -> new Color.Unrecognized(1));
        assertThrows(IllegalArgumentException.class, () -> Color.fromTagNumber(0));
        assertThrows(DecodeException.class, () -> Color.decode(new byte[] {0, 0}));
    }

    @Test
    void switches() {
        assertEquals("high", name(Level.HIGH));
        assertEquals("max", name(Level.fromTagNumber(65535)));
        assertEquals("2", name(Level.fromTagNumber(2)));
    }

    @Test
    void json() throws Exception {
        assertSame(Level.HIGH, Level.fromJson("\"High\""));
        assertSame(Level.HIGH, Level.fromJson("300"));
        assertSame(Level.HIGH, Level.fromJson("\"300\""));
        assertThrows(JsonException.class, () -> Level.fromJson("\"high\""));
        assertThrows(JsonException.class, () -> Level.fromJson("0"));
        assertThrows(JsonException.class, () -> Level.fromJson("65536"));
        assertThrows(JsonException.class, () -> Level.fromJson("\"0300\""));
    }

    /**
     * Names a level with an exhaustive switch.
     *
     * @param level the level
     * @return the name
     */
    private static String name(Level level) {
        return switch (level) {
            case Level.Known known ->
                    switch (known) {
                        case HIGH -> "high";
                        case LOW -> "low";
                        case MAX -> "max";
                    };
            case Level.Unrecognized unrecognized -> Integer.toString(unrecognized.tagNumber());
        };
    }
}
