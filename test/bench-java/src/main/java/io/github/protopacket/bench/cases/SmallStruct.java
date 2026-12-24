package io.github.protopacket.bench.cases;

import io.github.protopacket.Source;
import io.github.protopacket.bench.model.Checksum;
import io.github.protopacket.bench.model.SmallData;
import io.github.protopacket.bench.pp_struct.small.Role;
import io.github.protopacket.bench.pp_struct.small.Small;
import io.github.protopacket.bench.pp_struct.small.SmallBuilder;
import io.github.protopacket.bench.pp_struct.small.SmallRef;
import io.github.protopacket.types.Millitime;

/** The {@code small} dataset, as a struct. */
final class SmallStruct extends Case<SmallData, Small, SmallRef> {

    /**
     * Creates the case.
     *
     * @param data the data
     */
    SmallStruct(SmallData data) {
        super(data, create(data), Small.CODEC, SmallRef.VIEWER);
    }

    @Override
    Small toNative(SmallData data) {
        return create(data);
    }

    @Override
    Source<Small> toBuilder(SmallData data) {
        return new SmallBuilder(
                        data.id(),
                        data.userId(),
                        new Millitime(data.created()),
                        data.name(),
                        data.email(),
                        Role.fromTagNumber(data.role()),
                        data.isActive())
                .withAge(data.age());
    }

    @Override
    long sum(SmallRef small) {
        long h = Checksum.mix(Checksum.SEED, small.id());
        h = Checksum.mix(h, small.userId());
        h = Checksum.mix(h, small.createdMillis());
        h = Checksum.mixText(h, small.name());
        h = Checksum.mixText(h, small.email());
        h = Checksum.mix(h, small.role().tagNumber());
        h = Checksum.mix(h, small.active() ? 1 : 0);
        return Checksum.mixOption(h, small.age());
    }

    @Override
    long one(SmallRef small) {
        return small.email().length();
    }

    /**
     * Creates the value of the data.
     *
     * @param data the data
     * @return the value
     */
    private static Small create(SmallData data) {
        return new Small(
                        data.id(),
                        data.userId(),
                        new Millitime(data.created()),
                        data.name(),
                        data.email(),
                        Role.fromTagNumber(data.role()),
                        data.isActive())
                .withAge(data.age());
    }
}
