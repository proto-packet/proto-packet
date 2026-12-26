package io.github.protopacket.types;

import java.time.LocalDate;

/**
 * A calendar date, in days since the epoch: {@code 1970-01-01}.
 *
 * <p>The calendar is the Gregorian one, extended back before it was used.
 *
 * @param days the days since the epoch
 */
public record Date(int days) implements Comparable<Date> {

    /**
     * Creates the date of a local date.
     *
     * @param date the local date
     * @return the date
     * @throws ArithmeticException if the local date is out of the range of a {@code date}
     */
    public static Date of(LocalDate date) {
        return new Date(Math.toIntExact(date.toEpochDay()));
    }

    /**
     * Creates the date of the {@code year}, the {@code month} and the {@code day}.
     *
     * @param year the year, with 0 before 1 and negative years before it
     * @param month the month, from 1 to 12
     * @param day the day of the month, from 1
     * @return the date
     * @throws IllegalArgumentException if there is no such date of a {@code date}
     */
    public static Date of(long year, int month, int day) {
        if (month < 1 || month > 12 || day < 1 || day > daysInMonth(year, month)) {
            throw new IllegalArgumentException("not a date");
        }
        long days = daysFromCivil(year, month, day);
        if (days < Integer.MIN_VALUE || days > Integer.MAX_VALUE) {
            throw new IllegalArgumentException("a date out of range");
        }
        return new Date((int) days);
    }

    /**
     * Parses an ISO 8601 calendar date, such as {@code 2024-02-29}.
     *
     * <p>A year has 4 to 7 digits. A year before 0 or after 9999 has a sign, and no other year
     * does.
     *
     * @param text the text
     * @return the date
     * @throws IllegalArgumentException if the text is not a date
     */
    public static Date parse(String text) {
        int index = 0;
        int sign = 0;
        if (!text.isEmpty() && (text.charAt(0) == '-' || text.charAt(0) == '+')) {
            sign = text.charAt(0) == '-' ? -1 : 1;
            index = 1;
        }
        int dash = text.indexOf('-', index);
        if (dash < 0 || text.length() - dash != 6 || text.charAt(dash + 3) != '-') {
            throw new IllegalArgumentException("not a date: " + text);
        }
        int digits = dash - index;
        if (digits < 4 || digits > 7 || (digits > 4 && text.charAt(index) == '0')) {
            throw new IllegalArgumentException("not a date: " + text);
        }
        long year = (sign == 0 ? 1 : sign) * parseDigits(text, index, dash);
        if ((sign != 0) == (year >= 0 && year <= 9999)) {
            throw new IllegalArgumentException("not a date: " + text);
        }
        int month = (int) parseDigits(text, dash + 1, dash + 3);
        int day = (int) parseDigits(text, dash + 4, dash + 6);
        return of(year, month, day);
    }

    /**
     * Parses the decimal digits of the text from the index {@code from} to {@code to}.
     *
     * @param text the text
     * @param from the index of the first digit
     * @param to the index after the last digit
     * @return the value
     */
    private static long parseDigits(String text, int from, int to) {
        long value = 0;
        for (int index = from; index < to; index++) {
            char c = text.charAt(index);
            if (c < '0' || c > '9') {
                throw new IllegalArgumentException("not a date: " + text);
            }
            value = 10 * value + (c - '0');
        }
        return value;
    }

    /**
     * Gets the local date.
     *
     * @return the local date
     */
    public LocalDate toLocalDate() {
        return LocalDate.ofEpochDay(this.days);
    }

    @Override
    public int compareTo(Date other) {
        return Integer.compare(this.days, other.days);
    }

    /**
     * Gets the ISO 8601 text of the date, such as {@code 2024-02-29}.
     *
     * <p>A year before 0 or after 9999 has a sign.
     *
     * @return the text
     */
    @Override
    public String toString() {
        long days = this.days + 719_468L;
        long era = Math.floorDiv(days, 146_097L);
        long dayOfEra = days - era * 146_097L;
        long yearOfEra =
                (dayOfEra - dayOfEra / 1460 + dayOfEra / 36_524 - dayOfEra / 146_096) / 365;
        long dayOfYear = dayOfEra - (365 * yearOfEra + yearOfEra / 4 - yearOfEra / 100);
        long shiftedMonth = (5 * dayOfYear + 2) / 153;
        long day = dayOfYear - (153 * shiftedMonth + 2) / 5 + 1;
        long month = shiftedMonth < 10 ? shiftedMonth + 3 : shiftedMonth - 9;
        long year = yearOfEra + era * 400 + (month <= 2 ? 1 : 0);
        StringBuilder text = new StringBuilder(12);
        if (year < 0) {
            text.append('-');
        } else if (year > 9999) {
            text.append('+');
        }
        String digits = Long.toString(Math.abs(year));
        text.append("0".repeat(Math.max(4 - digits.length(), 0))).append(digits);
        text.append(month < 10 ? "-0" : "-").append(month);
        text.append(day < 10 ? "-0" : "-").append(day);
        return text.toString();
    }

    /**
     * Gets the number of days in the month of the year.
     *
     * @param year the year
     * @param month the month
     * @return the number of days
     */
    private static int daysInMonth(long year, int month) {
        return switch (month) {
            case 2 -> year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) ? 29 : 28;
            case 4, 6, 9, 11 -> 30;
            default -> 31;
        };
    }

    /**
     * Gets the days since the epoch of the date.
     *
     * @param year the year
     * @param month the month
     * @param day the day of the month
     * @return the days
     */
    private static long daysFromCivil(long year, int month, int day) {
        long y = month <= 2 ? year - 1 : year;
        long era = Math.floorDiv(y, 400L);
        long yearOfEra = y - era * 400;
        long dayOfYear = (153L * (month > 2 ? month - 3 : month + 9) + 2) / 5 + day - 1;
        long dayOfEra = yearOfEra * 365 + yearOfEra / 4 - yearOfEra / 100 + dayOfYear;
        return era * 146_097 + dayOfEra - 719_468;
    }
}
