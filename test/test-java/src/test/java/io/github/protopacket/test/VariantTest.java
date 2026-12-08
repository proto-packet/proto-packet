package io.github.protopacket.test;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.github.protopacket.DecodeException;
import io.github.protopacket.json.JsonException;
import io.github.protopacket.types.ByteList;

import org.junit.jupiter.api.Test;

import variants.empty_cases.Signal;
import variants.empty_cases.Value;

/** Tests the generated variants. */
class VariantTest {

    @Test
    void cases() throws Exception {
        Value value = new Value.Number(7);
        assertEquals(2, value.tagNumber());
        assertArrayEquals(new byte[] {2, 0, 7, 0, 0, 0}, value.encode());
        assertEquals(value, Value.decode(value.encode()));
        assertEquals("{\"Number\":7}", value.toJson());
        assertEquals("\"None\"", new Value.None().toJson());
        assertEquals(new Value.None(), new Value.None());
    }

    @Test
    void emptyCasesInJson() throws Exception {
        assertEquals(new Signal.Stop(), Signal.fromJson("\"Stop\""));
        assertEquals(new Signal.Stop(), Signal.fromJson("{\"Stop\":null}"));
        assertEquals(new Signal.Stop(), Signal.fromJson("{\"2\":\"\"}"));
        assertThrows(JsonException.class, () -> Signal.fromJson("{}"));
        assertThrows(JsonException.class, () -> Signal.fromJson("{\"Start\":null,\"Stop\":null}"));
        assertThrows(JsonException.class, () -> Signal.fromJson("\"Pause\""));
    }

    @Test
    void unrecognizedCasesAreKept() throws Exception {
        byte[] bytes = {9, 0, 1, 2};
        Signal signal = Signal.decode(bytes);
        assertEquals(new Signal.Unrecognized(9, ByteList.of((byte) 1, (byte) 2)), signal);
        assertArrayEquals(bytes, signal.encode());
        assertEquals("{\"9\":\"AQI=\"}", signal.toJson());
        assertEquals(signal, Signal.fromJson(signal.toJson()));
        assertThrows(
                IllegalArgumentException.class, () -> new Signal.Unrecognized(1, ByteList.of()));
    }

    @Test
    void emptyCasesHaveNoValue() {
        assertThrows(DecodeException.class, () -> Signal.decode(new byte[] {1, 0, 0}));
        assertThrows(DecodeException.class, () -> Signal.decode(new byte[0]));
    }

    @Test
    void orderIsTheOrderOfTheBytes() {
        assertTrue(new Value.None().compareTo(new Value.Number(0)) < 0);
        assertTrue(new Value.Number(256).compareTo(new Value.Number(1)) < 0);
    }
}
