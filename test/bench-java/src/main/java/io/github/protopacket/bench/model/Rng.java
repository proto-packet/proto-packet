package io.github.protopacket.bench.model;

/**
 * A small generator of numbers, so the data is the same on every run, and the same as the Rust
 * benchmark's.
 */
final class Rng {

    /** The state, which is never 0. */
    private long state;

    /**
     * Creates a new generator.
     *
     * @param seed the first state
     */
    Rng(long seed) {
        this.state = seed;
    }

    /**
     * Gets a number from 0 and below the bound.
     *
     * @param bound the bound
     * @return the number
     */
    int below(int bound) {
        return (int) Long.remainderUnsigned(next(), bound);
    }

    /**
     * Gets one of the items.
     *
     * @param <T> the type of the items
     * @param items the items
     * @return the item
     */
    <T> T pick(T[] items) {
        return items[below(items.length)];
    }

    /**
     * Gets a float from -100 to 100 with 3 decimals, which is never {@code -0.0} or a NaN.
     *
     * @return the float
     */
    float nextFloat() {
        return below(200_000) / 1000.0f - 100.0f;
    }

    /**
     * Gets the next number.
     *
     * @return the number
     */
    private long next() {
        this.state ^= this.state << 13;
        this.state ^= this.state >>> 7;
        this.state ^= this.state << 17;
        return this.state * 0x2545_F491_4F6C_DD1DL;
    }
}
