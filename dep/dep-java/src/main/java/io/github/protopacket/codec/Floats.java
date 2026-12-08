package io.github.protopacket.codec;

/**
 * The functions of floats, which have one NaN and no {@code -0.0}.
 *
 * <p>Floats are ordered by number, with the NaN after every other value.
 */
public final class Floats {

    private Floats() {}

    /**
     * Normalizes a {@code float}: {@code -0.0} becomes {@code 0.0}, and every NaN the one NaN.
     *
     * @param value the value
     * @return the normalized value
     */
    public static float normalize(float value) {
        if (value == 0.0f) {
            return 0.0f;
        }
        return value != value ? Float.NaN : value;
    }

    /**
     * Normalizes a {@code double}: {@code -0.0} becomes {@code 0.0}, and every NaN the one NaN.
     *
     * @param value the value
     * @return the normalized value
     */
    public static double normalize(double value) {
        if (value == 0.0) {
            return 0.0;
        }
        return value != value ? Double.NaN : value;
    }

    /**
     * Compares two {@code float} values by number, with the NaN last.
     *
     * @param a the first value
     * @param b the second value
     * @return the order of {@code a} to {@code b}
     */
    public static int compare(float a, float b) {
        return Float.compare(normalize(a), normalize(b));
    }

    /**
     * Compares two {@code double} values by number, with the NaN last.
     *
     * @param a the first value
     * @param b the second value
     * @return the order of {@code a} to {@code b}
     */
    public static int compare(double a, double b) {
        return Double.compare(normalize(a), normalize(b));
    }

    /**
     * Gets the hash code of a {@code float}, the same for equal values.
     *
     * @param value the value
     * @return the hash code
     */
    public static int hash(float value) {
        return Float.hashCode(normalize(value));
    }

    /**
     * Gets the hash code of a {@code double}, the same for equal values.
     *
     * @param value the value
     * @return the hash code
     */
    public static int hash(double value) {
        return Double.hashCode(normalize(value));
    }
}
