package io.github.protopacket.types;

import io.github.protopacket.codec.FloatText;

/**
 * A probability of 16 bits, the value of a {@code p16}.
 *
 * <p>It is {@code bits / 65535}, so 0 and 1 are exact. Every bit pattern is a value, and it is
 * ordered by number.
 *
 * @param bits the unsigned bits
 */
public record Probability16(short bits) implements Comparable<Probability16> {

    /** The probability 0. */
    public static final Probability16 ZERO = new Probability16((short) 0);

    /** The probability 1. */
    public static final Probability16 ONE = new Probability16((short) 0xFFFF);

    /** The largest bits. */
    private static final double MAX = 0xFFFF;

    /**
     * Creates the probability nearest to the {@code value}.
     *
     * <p>The value is clamped to 0 and 1, NaN is 0, and a tie rounds up.
     *
     * @param value the value
     * @return the probability
     */
    public static Probability16 of(double value) {
        return new Probability16((short) Math.round(Probabilities.clamp(value) * MAX));
    }

    /**
     * Gets the probability as a {@code double}, nearest to {@code bits / 65535}.
     *
     * <p>The {@code double} is read back as the same probability by {@link #of}.
     *
     * @return the value
     */
    public double toDouble() {
        return Short.toUnsignedInt(this.bits) / MAX;
    }

    @Override
    public int compareTo(Probability16 other) {
        return Short.compareUnsigned(this.bits, other.bits);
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
