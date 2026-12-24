package io.github.protopacket.bench.model;

import java.util.Arrays;
import java.util.Optional;
import java.util.stream.IntStream;

/**
 * A record of 32 optional fields, of which a few are present.
 *
 * <p>It shows the cost of a value that has few of its fields, which is the usual shape of a value
 * that can get new fields.
 *
 * @param fields the fields by index, where an absent one is {@code null}
 */
public record WideData(Integer[] fields) implements Dataset {

    /** The index of the field that the {@code readOne} measurement reads, which is always there. */
    private static final int READ_INDEX = 19;

    /**
     * Creates the dataset.
     *
     * @param present the number of present fields: 2, 8 or 32
     * @return the dataset
     */
    public static WideData create(int present) {
        int[] indexes =
                switch (present) {
                    case 2 -> new int[] {4, 19};
                    case 8 -> new int[] {1, 2, 6, 10, 11, 19, 26, 30};
                    default -> IntStream.range(0, 32).toArray();
                };
        Integer[] fields = new Integer[32];
        Arrays.stream(indexes).forEach((int index) -> fields[index] = (index + 1) * 1_000_003);
        return new WideData(fields);
    }

    @Override
    public long checksum() {
        long h = Checksum.SEED;
        for (Integer field : this.fields) {
            h = Checksum.mixOption(h, Optional.ofNullable(field));
        }
        return h;
    }

    @Override
    public long readOne() {
        return this.fields[READ_INDEX];
    }
}
