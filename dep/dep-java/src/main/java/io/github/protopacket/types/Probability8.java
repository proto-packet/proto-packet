package io.github.protopacket.types;

import io.github.protopacket.codec.FloatText;

/**
 * A probability of 8 bits, the value of a {@code p8}.
 *
 * <p>It is {@code bits / 255}, so 0 and 1 are exact. Every bit pattern is a value, and it is
 * ordered by number.
 *
 * @param bits the unsigned bits
 */
public record Probability8(byte bits) implements Comparable<Probability8> {

    /** The probability 0. */
    public static final Probability8 ZERO = new Probability8((byte) 0);

    /** The probability 1. */
    public static final Probability8 ONE = new Probability8((byte) 0xFF);

    /** The largest bits. */
    private static final double MAX = 0xFF;

    /**
     * Creates the probability nearest to the {@code value}.
     *
     * <p>The value is clamped to 0 and 1, NaN is 0, and a tie rounds up.
     *
     * @param value the value
     * @return the probability
     */
    public static Probability8 of(double value) {
        return new Probability8((byte) Math.round(Probabilities.clamp(value) * MAX));
    }

    /**
     * Gets the probability as a {@code double}, nearest to {@code bits / 255}.
     *
     * <p>The {@code double} is read back as the same probability by {@link #of}.
     *
     * @return the value
     */
    public double toDouble() {
        return Byte.toUnsignedInt(this.bits) / MAX;
    }

    @Override
    public int compareTo(Probability8 other) {
        return Byte.compareUnsigned(this.bits, other.bits);
    }

    /**
     * Gets the text of the {@code double} of the probability.
     *
     * @return the text
     */
    @Override
    public String toString() {
        return FloatText.of(toDouble());
    }
}
