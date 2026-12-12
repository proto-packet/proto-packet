package io.github.protopacket.types;

/** The functions the probabilities share. */
final class Probabilities {

    private Probabilities() {}

    /**
     * Clamps a value to 0 and 1, with NaN as 0.
     *
     * @param value the value
     * @return the clamped value
     */
    static double clamp(double value) {
        return value > 0.0 ? Math.min(value, 1.0) : 0.0;
    }
}
