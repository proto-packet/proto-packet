package io.github.protopacket.bench.model;

import java.util.Optional;

/**
 * A small record of mixed fields, which shows the cost of one value.
 *
 * @param id the ID
 * @param userId the ID of the user
 * @param created when it was created, in milliseconds
 * @param name the name
 * @param email the email address
 * @param role the tag number of the role
 * @param isActive if it is active
 * @param age the age
 */
public record SmallData(
        long id,
        int userId,
        long created,
        String name,
        String email,
        int role,
        boolean isActive,
        int age)
        implements Dataset {

    /**
     * Creates the dataset.
     *
     * @return the dataset
     */
    public static SmallData create() {
        return new SmallData(
                0x0123_4567_89AB_CDEFL,
                48_151_623,
                1_763_424_000_123L,
                "Alice Johnson",
                "alice.johnson@example.com",
                2,
                true,
                34);
    }

    @Override
    public long checksum() {
        long h = Checksum.mix(Checksum.SEED, this.id);
        h = Checksum.mix(h, this.userId);
        h = Checksum.mix(h, this.created);
        h = Checksum.mixText(h, this.name);
        h = Checksum.mixText(h, this.email);
        h = Checksum.mix(h, this.role);
        h = Checksum.mix(h, this.isActive ? 1 : 0);
        return Checksum.mixOption(h, Optional.of(this.age));
    }

    @Override
    public long readOne() {
        return this.email.length();
    }
}
