package io.github.protopacket.types;

import java.time.LocalTime;

/**
 * A time of day, in nanoseconds since midnight.
 *
 * <p>A time of day has no date and no time zone. It is less than a day, so the last one is
 * {@code 23:59:59.999999999}, and a leap second has none.
 *
 * @param nanos the nanoseconds since midnight
 */
public record TimeOfDay(long nanos) implements Comparable<TimeOfDay> {

    /** The number of nanoseconds in a day, which every time of day is less than. */
    public static final long NANOS_PER_DAY = 86_400_000_000_000L;

    /**
     * Creates a new time of day.
     *
     * @param nanos the nanoseconds since midnight
     * @throws IllegalArgumentException if the nanoseconds are not from 0 to less than a day
     */
    public TimeOfDay {
        if (!isValid(nanos)) {
            throw new IllegalArgumentException("not a time of day: " + nanos);
        }
    }

    /**
     * Checks if the nanoseconds since midnight are a time of day.
     *
     * @param nanos the nanoseconds
     * @return whether they are from 0 to less than a day
     */
    public static boolean isValid(long nanos) {
        return nanos >= 0 && nanos < NANOS_PER_DAY;
    }

    /**
     * Creates the time of day of its parts.
     *
     * @param hour the hour, from 0 to 23
     * @param minute the minute, from 0 to 59
     * @param second the second, from 0 to 59
     * @param nano the nanosecond, from 0 to 999999999
     * @return the time of day
     * @throws IllegalArgumentException if a part is out of its range
     */
    public static TimeOfDay of(int hour, int minute, int second, int nano) {
        if (hour < 0
                || hour > 23
                || minute < 0
                || minute > 59
                || second < 0
                || second > 59
                || nano < 0
                || nano > 999_999_999) {
            throw new IllegalArgumentException("not a time of day");
        }
        return new TimeOfDay(((hour * 60L + minute) * 60L + second) * 1_000_000_000L + nano);
    }

    /**
     * Creates the time of day of a local time.
     *
     * @param time the local time
     * @return the time of day
     */
    public static TimeOfDay of(LocalTime time) {
        return new TimeOfDay(time.toNanoOfDay());
    }

    /**
     * Parses an ISO 8601 time of day, such as {@code 13:45:30} or {@code 13:45:30.25}.
     *
     * <p>Each part has 2 digits, and the fraction of a second has 1 to 9 digits.
     *
     * @param text the text
     * @return the time of day
     * @throws IllegalArgumentException if the text is not a time of day
     */
    public static TimeOfDay parse(String text) {
        int length = text.length();
        if (length < 8
                || text.charAt(2) != ':'
                || text.charAt(5) != ':'
                || (length > 8 && (text.charAt(8) != '.' || length == 9 || length > 18))) {
            throw new IllegalArgumentException("not a time of day: " + text);
        }
        int nano = 0;
        for (int index = 9; index < 18; index++) {
            nano = 10 * nano + (index < length ? digit(text, index) : 0);
        }
        return of(twoDigits(text, 0), twoDigits(text, 3), twoDigits(text, 6), nano);
    }

    /**
     * Gets the number of the 2 digits at the {@code index} of the text.
     *
     * @param text the text
     * @param index the index of the first digit
     * @return the number
     */
    private static int twoDigits(String text, int index) {
        return 10 * digit(text, index) + digit(text, index + 1);
    }

    /**
     * Gets the digit at the {@code index} of the text.
     *
     * @param text the text
     * @param index the index
     * @return the digit
     */
    private static int digit(String text, int index) {
        char c = text.charAt(index);
        if (c < '0' || c > '9') {
            throw new IllegalArgumentException("not a time of day: " + text);
        }
        return c - '0';
    }

    /**
     * Gets the local time.
     *
     * @return the local time
     */
    public LocalTime toLocalTime() {
        return LocalTime.ofNanoOfDay(this.nanos);
    }

    @Override
    public int compareTo(TimeOfDay other) {
        return Long.compare(this.nanos, other.nanos);
    }

    /**
     * Gets the ISO 8601 text, such as {@code 13:45:30.25}, with no zeros after the fraction.
     *
     * @return the text
     */
    @Override
    public String toString() {
        long seconds = this.nanos / 1_000_000_000L;
        int nano = (int) (this.nanos % 1_000_000_000L);
        StringBuilder text = new StringBuilder(18);
        appendTwoDigits(text, seconds / 3600).append(':');
        appendTwoDigits(text, seconds / 60 % 60).append(':');
        appendTwoDigits(text, seconds % 60);
        if (nano != 0) {
            String fraction = Integer.toString(nano + 1_000_000_000);
            int end = fraction.length();
            while (fraction.charAt(end - 1) == '0') {
                end--;
            }
            text.append('.').append(fraction, 1, end);
        }
        return text.toString();
    }

    /**
     * Appends the 2 digits of the {@code value}.
     *
     * @param text the text
     * @param value the value, from 0 to 99
     * @return the text
     */
    private static StringBuilder appendTwoDigits(StringBuilder text, long value) {
        return text.append((char) ('0' + value / 10)).append((char) ('0' + value % 10));
    }
}
