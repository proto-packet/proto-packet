package io.github.protopacket.test;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import io.github.protopacket.DecodeException;
import io.github.protopacket.EncodeException;
import io.github.protopacket.Packet;
import io.github.protopacket.json.JsonException;

import levels.messages.Vine;
import levels.messages.VineBuf;
import levels.structs.Branch;
import levels.structs.BranchBuf;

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

        // Setting a whole field on a struct buf counts the buf itself as a level.
        BranchBuf buf = BranchBuf.from(branch());
        Branch maxChild = branches(Packet.MAX_NESTED_LEVELS - 1);
        buf.setNext(maxChild);
        byte[] valid = buf.encode();
        assertEquals(branch().withNext(maxChild), Branch.decode(valid));
        EncodeException bufError = assertThrows(EncodeException.class, () -> buf.setNext(branch));
        assertEquals(EncodeException.Reason.NESTED_TOO_DEEP, bufError.reason());
        assertArrayEquals(valid, buf.encode());
    }

    @Test
    void messages() throws Exception {
        Vine vine = new Vine();
        Vine maxChild = vine;
        for (int level = 1; level < Packet.MAX_NESTED_LEVELS; level++) {
            maxChild = vine;
            vine = new Vine().withNext(vine);
        }
        assertEquals(vine, Vine.decode(vine.encode()));
        Vine deeper = new Vine().withNext(vine);
        assertThrows(EncodeException.class, deeper::encode);

        // Setting a whole field on a message buf counts the buf itself as a level.
        VineBuf buf = VineBuf.from(new Vine());
        buf.setNext(maxChild);
        byte[] valid = buf.encode();
        assertEquals(new Vine().withNext(maxChild), Vine.decode(valid));
        Vine finalVine = vine;
        EncodeException bufError =
                assertThrows(EncodeException.class, () -> buf.setNext(finalVine));
        assertEquals(EncodeException.Reason.NESTED_TOO_DEEP, bufError.reason());
        assertArrayEquals(valid, buf.encode());
    }

    /**
     * Creates a branch with no buds and no labels.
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
