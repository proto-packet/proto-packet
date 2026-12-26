package io.github.protopacket.types;

import io.github.protopacket.codec.FloatText;

/**
 * A probability of 32 bits, the value of a {@code p32}.
 *
 * <p>It is {@code bits / 4294967295}, so 0 and 1 are exact. Every bit pattern is a value, and it
 * is ordered by number.
 *
 * @param bits the unsigned bits
 */
public record Probability32(int bits) implements Comparable<Probability32> {

    /** The probability 0. */
    public static final Probability32 ZERO = new Probability32(0);

    /** The probability 1. */
    public static final Probability32 ONE = new Probability32(0xFFFF_FFFF);

    /** The largest bits. */
    private static final double MAX = 0xFFFF_FFFFL;

    /**
     * Creates the probability nearest to the {@code value}.
     *
     * <p>The value is clamped to 0 and 1, NaN is 0, and a tie rounds up.
     *
     * @param value the value
     * @return the probability
     */
    public static Probability32 of(double value) {
        return new Probability32((int) Math.round(Probabilities.clamp(value) * MAX));
    }

    /**
     * Gets the probability as a {@code double}, nearest to {@code bits / 4294967295}.
     *
     * <p>The {@code double} is read back as the same probability by {@link #of}.
     *
     * @return the value
     */
    public double toDouble() {
        return Integer.toUnsignedLong(this.bits) / MAX;
    }

    @Override
    public int compareTo(Probability32 other) {
        return Integer.compareUnsigned(this.bits, other.bits);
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
