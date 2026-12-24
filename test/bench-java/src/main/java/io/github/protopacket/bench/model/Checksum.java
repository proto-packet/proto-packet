package io.github.protopacket.bench.model;

import java.util.Optional;

/**
 * The checksum that every form folds the values of a dataset into, in the same order.
 *
 * <p>A form that reads a wrong value fails the check that runs before the timing.
 */
public final class Checksum {

    /** The start of every checksum. */
    public static final long SEED = 0xCBF2_9CE4_8422_2325L;

    private Checksum() {}

    /**
     * Folds a value into a checksum.
     *
     * @param h the checksum
     * @param value the value
     * @return the new checksum
     */
    public static long mix(long h, long value) {
        return Long.rotateLeft((h ^ value) * 0x0000_0100_0000_01B3L, 23);
    }

    /**
     * Folds a text into a checksum: its length, its first char and its last char.
     *
     * <p>The chars in between aren't read, so the cost of getting to a string is timed, but not
     * reading all of it.
     *
     * @param h the checksum
     * @param text the text
     * @return the new checksum
     */
    public static long mixText(long h, String text) {
        int length = text.length();
        long mixed = mix(h, length);
        return length == 0
                ? mixed
                : mix(mixed, (long) text.charAt(0) << 8 | text.charAt(length - 1));
    }

    /**
     * Folds an optional number into a checksum.
     *
     * @param h the checksum
     * @param value the number
     * @return the new checksum
     */
    public static long mixOption(long h, Optional<Integer> value) {
        return value.isPresent() ? mix(mix(h, 1), Integer.toUnsignedLong(value.get())) : mix(h, 0);
    }

    /**
     * Folds a point into a checksum, by the bits of its floats.
     *
     * @param h the checksum
     * @param x the x
     * @param y the y
     * @param z the z
     * @return the new checksum
     */
    public static long mixPoint(long h, float x, float y, float z) {
        return mix(mix(mix(h, bits(x)), bits(y)), bits(z));
    }

    /**
     * Gets the bits of a float, as an unsigned number.
     *
     * @param value the float
     * @return the bits
     */
    public static long bits(float value) {
        return Integer.toUnsignedLong(Float.floatToRawIntBits(value));
    }

    /**
     * Gets the index of the element that the {@code readOne} measurement reads.
     *
     * <p>It is 9/10 of the way in, so a format that reads its elements in order goes past most of
     * them.
     *
     * @param count the number of elements
     * @return the index
     */
    public static int readIndex(int count) {
        return count * 9 / 10;
    }
}
