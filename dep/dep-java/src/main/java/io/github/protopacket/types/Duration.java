package io.github.protopacket.types;

/**
 * A duration of time in nanoseconds, which can be negative.
 *
 * @param nanos the nanoseconds
 */
public record Duration(long nanos) implements Comparable<Duration> {

    /**
     * Creates the duration of a Java duration.
     *
     * @param duration the Java duration
     * @return the duration
     * @throws ArithmeticException if the duration is out of the range of a {@code duration}
     */
    public static Duration of(java.time.Duration duration) {
        return new Duration(duration.toNanos());
    }

    /**
     * Gets the Java duration.
     *
     * @return the Java duration
     */
    public java.time.Duration toDuration() {
        return java.time.Duration.ofNanos(this.nanos);
    }

    @Override
    public int compareTo(Duration other) {
        return Long.compare(this.nanos, other.nanos);
    }

    /**
     * Gets the nanoseconds as text.
     *
     * @return the text
     */
    @Override
    public String toString() {
        return Long.toString(this.nanos);
    }
}
