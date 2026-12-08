package io.github.protopacket.test;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import io.github.protopacket.DecodeException;
import io.github.protopacket.EncodeException;
import io.github.protopacket.Packet;
import io.github.protopacket.json.JsonException;

import levels.messages.Vine;
import levels.structs.Branch;

import org.junit.jupiter.api.Test;

import java.util.List;
import java.util.Map;

/** Tests that values nest at most 64 levels. */
class LevelsTest {

    @Test
    void structs() throws Exception {
        Branch branch = branches(Packet.MAX_NESTED_LEVELS);
        assertEquals(branch, Branch.decode(branch.encode()));
        assertEquals(branch, Branch.fromJson(branch.toJson()));

        Branch deeper = branch().withNext(branch);
        assertThrows(EncodeException.class, deeper::encode);
        byte[] bytes = branch().withNext(branches(Packet.MAX_NESTED_LEVELS - 1)).encode();
        DecodeException error =
                assertThrows(
                        DecodeException.class,
                        () -> Branch.decode(bytes, 0, bytes.length, Packet.MAX_NESTED_LEVELS - 1));
        assertEquals(DecodeException.Reason.NESTED_TOO_DEEP, error.reason());
        assertThrows(JsonException.class, () -> Branch.fromJson(deeper.toJson()));
    }

    @Test
    void messages() throws Exception {
        Vine vine = new Vine();
        for (int level = 1; level < Packet.MAX_NESTED_LEVELS; level++) {
            vine = new Vine().withNext(vine);
        }
        assertEquals(vine, Vine.decode(vine.encode()));
        Vine deeper = new Vine().withNext(vine);
        assertThrows(EncodeException.class, deeper::encode);
    }

    /**
     * Creates a branch with no buds & no labels.
     *
     * @return the branch
     */
    private static Branch branch() {
        return new Branch(List.of(), Map.of());
    }

    /**
     * Nests branches.
     *
     * @param levels the number of branches
     * @return the outer branch
     */
    private static Branch branches(int levels) {
        Branch branch = branch();
        for (int level = 1; level < levels; level++) {
            branch = branch().withNext(branch);
        }
        return branch;
    }
}
