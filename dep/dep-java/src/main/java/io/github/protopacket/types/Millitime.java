package io.github.protopacket.types;

import java.time.Instant;

/**
 * A point in time, in milliseconds since the epoch: {@code 1970-01-01 00:00:00 UTC}.
 *
 * <p>Leap seconds are not counted.
 *
 * @param millis the milliseconds since the epoch
 */
public record Millitime(long millis) implements Comparable<Millitime> {

    /**
     * Creates the point in time of an instant, rounded down to its millisecond.
     *
     * @param instant the instant
     * @return the point in time
     * @throws ArithmeticException if the instant is out of the range of a {@code millitime}
     */
    public static Millitime of(Instant instant) {
        return new Millitime(instant.toEpochMilli());
    }

    /**
     * Gets the instant.
     *
     * @return the instant
     */
    public Instant toInstant() {
        return Instant.ofEpochMilli(this.millis);
    }

    @Override
    public int compareTo(Millitime other) {
        return Long.compare(this.millis, other.millis);
    }

    /**
     * Gets the milliseconds since the epoch as text.
     *
     * @return the text
     */
    @Override
    public String toString() {
        return Long.toString(this.millis);
    }
}
