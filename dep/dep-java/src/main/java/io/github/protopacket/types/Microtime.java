package io.github.protopacket.types;

import java.time.Instant;

/**
 * A point in time, in microseconds since the epoch: {@code 1970-01-01 00:00:00 UTC}.
 *
 * <p>Leap seconds are not counted.
 *
 * @param micros the microseconds since the epoch
 */
public record Microtime(long micros) implements Comparable<Microtime> {

    /**
     * Creates the point in time of an instant, rounded down to its microsecond.
     *
     * @param instant the instant
     * @return the point in time
     * @throws ArithmeticException if the instant is out of the range of a {@code microtime}
     */
    public static Microtime of(Instant instant) {
        long seconds = Math.multiplyExact(instant.getEpochSecond(), 1_000_000L);
        return new Microtime(Math.addExact(seconds, instant.getNano() / 1_000));
    }

    /**
     * Gets the instant.
     *
     * @return the instant
     */
    public Instant toInstant() {
        long seconds = Math.floorDiv(this.micros, 1_000_000L);
        long nanos = Math.floorMod(this.micros, 1_000_000L) * 1_000L;
        return Instant.ofEpochSecond(seconds, nanos);
    }

    @Override
    public int compareTo(Microtime other) {
        return Long.compare(this.micros, other.micros);
    }

    /**
     * Gets the microseconds since the epoch as text.
     *
     * @return the text
     */
    @Override
    public String toString() {
        return Long.toString(this.micros);
    }
}
