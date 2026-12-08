package io.github.protopacket.types;

import java.time.Instant;

/**
 * A point in time, in nanoseconds since the epoch: {@code 1970-01-01 00:00:00 UTC}.
 *
 * <p>Leap seconds are not counted.
 *
 * @param nanos the nanoseconds since the epoch
 */
public record Nanotime(long nanos) implements Comparable<Nanotime> {

    /**
     * Creates the point in time of an instant.
     *
     * @param instant the instant
     * @return the point in time
     * @throws ArithmeticException if the instant is out of the range of a {@code nanotime}
     */
    public static Nanotime of(Instant instant) {
        long seconds = Math.multiplyExact(instant.getEpochSecond(), 1_000_000_000L);
        return new Nanotime(Math.addExact(seconds, instant.getNano()));
    }

    /**
     * Gets the instant.
     *
     * @return the instant
     */
    public Instant toInstant() {
        return Instant.ofEpochSecond(0, this.nanos);
    }

    @Override
    public int compareTo(Nanotime other) {
        return Long.compare(this.nanos, other.nanos);
    }

    /**
     * Gets the nanoseconds since the epoch as text.
     *
     * @return the text
     */
    @Override
    public String toString() {
        return Long.toString(this.nanos);
    }
}
