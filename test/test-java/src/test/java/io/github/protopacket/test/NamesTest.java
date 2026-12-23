package io.github.protopacket.test;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

import structs.names.ClearNames;
import structs.names.FunctionNames;
import structs.names.KeywordNames;

/** Tests the names that are escaped with a trailing {@code _}, and their JSON names. */
class NamesTest {

    @Test
    void functionNames() throws Exception {
        FunctionNames names = new FunctionNames((byte) 1, (byte) 2, (byte) 3, (byte) 4, (byte) 5);
        assertEquals(1, names.new_());
        assertEquals(2, names.decode_());
        assertEquals(
                "{\"new\":1,\"decode\":2,\"as_bytes\":3,\"min\":4,\"into\":5}", names.toJson());
        assertEquals(names, FunctionNames.fromJson(names.toJson()));
    }

    @Test
    void keywordNames() {
        assertEquals(7, new KeywordNames((byte) 7).option());
    }

    @Test
    void fieldNamesOfOtherFunctions() {
        ClearNames names = new ClearNames((byte) 1, (byte) 2).withClearName((byte) 3);
        assertEquals(3, names.clearName());
    }
}
