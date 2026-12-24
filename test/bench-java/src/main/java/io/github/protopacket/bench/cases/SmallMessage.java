package io.github.protopacket.bench.cases;

import io.github.protopacket.Source;
import io.github.protopacket.bench.model.Checksum;
import io.github.protopacket.bench.model.SmallData;
import io.github.protopacket.bench.pp_message.small.Role;
import io.github.protopacket.bench.pp_message.small.Small;
import io.github.protopacket.bench.pp_message.small.SmallBuilder;
import io.github.protopacket.bench.pp_message.small.SmallRef;
import io.github.protopacket.types.Millitime;

/** The {@code small} dataset, as a message. */
final class SmallMessage extends Case<SmallData, Small, SmallRef> {

    /**
     * Creates the case.
     *
     * @param data the data
     */
    SmallMessage(SmallData data) {
        super(data, create(data), Small.CODEC, SmallRef.VIEWER);
    }

    @Override
    Small toNative(SmallData data) {
        return create(data);
    }

    @Override
    Source<Small> toBuilder(SmallData data) {
        return new SmallBuilder()
                .withId(data.id())
                .withUserId(data.userId())
                .withCreated(new Millitime(data.created()))
                .withName(data.name())
                .withEmail(data.email())
                .withRole(Role.fromTagNumber(data.role()))
                .withActive(data.isActive())
                .withAge(data.age());
    }

    @Override
    long sum(SmallRef small) {
        long h = Checksum.mix(Checksum.SEED, small.idOrDefault());
        h = Checksum.mix(h, small.userIdOrDefault());
        h = Checksum.mix(h, small.createdMillis());
        h = Checksum.mixText(h, small.name().orElseThrow());
        h = Checksum.mixText(h, small.email().orElseThrow());
        h = Checksum.mix(h, small.role().orElseThrow().tagNumber());
        h = Checksum.mix(h, small.activeOrDefault() ? 1 : 0);
        return Checksum.mixOption(h, small.age());
    }

    @Override
    long one(SmallRef small) {
        return small.email().orElseThrow().length();
    }

    /**
     * Creates the value of the data.
     *
     * @param data the data
     * @return the value
     */
    private static Small create(SmallData data) {
        return new Small()
                .withId(data.id())
                .withUserId(data.userId())
                .withCreated(new Millitime(data.created()))
                .withName(data.name())
                .withEmail(data.email())
                .withRole(Role.fromTagNumber(data.role()))
                .withActive(data.isActive())
                .withAge(data.age());
    }
}
