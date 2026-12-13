package io.github.protopacket.types;

import java.math.BigInteger;

/**
 * A 128-bit integer, the value of a {@code u128} or an {@code i128}.
 *
 * <p>An integer is its bits, so it is signed or unsigned by how it is read. Its order and its text
 * are signed, and the {@code Unsigned} functions read it as unsigned.
 *
 * @param high the high 64 bits
 * @param low the low 64 bits
 */
public record Int128(long high, long low) {

    /** The integer 0. */
    public static final Int128 ZERO = new Int128(0, 0);

    /** The bits of the largest {@code u128}. */
    private static final BigInteger MASK = BigInteger.ONE.shiftLeft(128).subtract(BigInteger.ONE);

    /** The smallest {@code i128}. */
    private static final BigInteger MIN_SIGNED = BigInteger.ONE.shiftLeft(127).negate();

    /** The largest {@code i128}. */
    private static final BigInteger MAX_SIGNED =
            BigInteger.ONE.shiftLeft(127).subtract(BigInteger.ONE);

    /**
     * Creates the integer of a {@code long}, extended with its sign.
     *
     * @param value the value
     * @return the integer
     */
    public static Int128 of(long value) {
        return new Int128(value >> 63, value);
    }

    /**
     * Creates the integer of an unsigned {@code long}.
     *
     * @param value the unsigned value
     * @return the integer
     */
    public static Int128 ofUnsigned(long value) {
        return new Int128(0, value);
    }

    /**
     * Creates the integer with the low 128 bits of the {@code value}.
     *
     * @param value the value
     * @return the integer
     */
    public static Int128 ofBits(BigInteger value) {
        BigInteger bits = value.and(MASK);
        return new Int128(bits.shiftRight(64).longValue(), bits.longValue());
    }

    /**
     * Creates the {@code i128} of the {@code value}.
     *
     * @param value the value
     * @return the integer
     * @throws ArithmeticException if the value is out of the range of an {@code i128}
     */
    public static Int128 ofSigned(BigInteger value) {
        if (value.compareTo(MIN_SIGNED) < 0 || value.compareTo(MAX_SIGNED) > 0) {
            throw new ArithmeticException("an i128 out of range");
        }
        return ofBits(value);
    }

    /**
     * Creates the {@code u128} of the {@code value}.
     *
     * @param value the value
     * @return the integer
     * @throws ArithmeticException if the value is out of the range of a {@code u128}
     */
    public static Int128 ofUnsigned(BigInteger value) {
        if (value.signum() < 0 || value.bitLength() > 128) {
            throw new ArithmeticException("a u128 out of range");
        }
        return ofBits(value);
    }

    /**
     * Parses the decimal text of an {@code i128}, with an optional {@code -}.
     *
     * @param text the text
     * @return the integer
     * @throws NumberFormatException if the text is not an {@code i128}
     */
    public static Int128 parse(String text) {
        try {
            return ofSigned(parseDigits(text, true));
        } catch (ArithmeticException e) {
            throw new NumberFormatException("an i128 out of range: " + text);
        }
    }

    /**
     * Parses the decimal text of a {@code u128}.
     *
     * @param text the text
     * @return the integer
     * @throws NumberFormatException if the text is not a {@code u128}
     */
    public static Int128 parseUnsigned(String text) {
        try {
            return ofUnsigned(parseDigits(text, false));
        } catch (ArithmeticException e) {
            throw new NumberFormatException("a u128 out of range: " + text);
        }
    }

    /**
     * Checks the text is digits after an optional {@code -} and parses them without excess
     * allocation on leading zeros.
     *
     * @param text the text
     * @param isSigned whether a {@code -} sign is allowed
     * @return the parsed integer
     */
    private static BigInteger parseDigits(String text, boolean isSigned) {
        boolean negative = isSigned && text.startsWith("-");
        int start = negative ? 1 : 0;
        if (start == text.length()) {
            throw new NumberFormatException("not an integer: " + text);
        }
        for (int index = start; index < text.length(); index++) {
            char c = text.charAt(index);
            if (c < '0' || c > '9') {
                throw new NumberFormatException("not an integer: " + text);
            }
        }
        int firstNonZero = start;
        while (firstNonZero < text.length() && text.charAt(firstNonZero) == '0') {
            firstNonZero++;
        }
        if (firstNonZero == text.length()) {
            return BigInteger.ZERO;
        }
        if (text.length() - firstNonZero > 39) {
            throw new NumberFormatException("an integer out of range: " + text);
        }
        return new BigInteger((negative ? "-" : "") + text.substring(firstNonZero), 10);
    }

    /**
     * Gets the signed value.
     *
     * @return the value
     */
    public BigInteger toBigInteger() {
        return BigInteger.valueOf(this.high).shiftLeft(64).or(toUnsignedBigInteger(this.low));
    }

    /**
     * Gets the unsigned value.
     *
     * @return the value
     */
    public BigInteger toUnsignedBigInteger() {
        return toUnsignedBigInteger(this.high).shiftLeft(64).or(toUnsignedBigInteger(this.low));
    }

    /**
     * Gets the unsigned value of a {@code long}.
     *
     * @param value the value
     * @return the unsigned value
     */
    private static BigInteger toUnsignedBigInteger(long value) {
        BigInteger result = BigInteger.valueOf(value & Long.MAX_VALUE);
        return value < 0 ? result.setBit(63) : result;
    }

    /**
     * Compares two integers as signed.
     *
     * @param a the first integer
     * @param b the second integer
     * @return the order of {@code a} to {@code b}
     */
    public static int compare(Int128 a, Int128 b) {
        int high = Long.compare(a.high, b.high);
        return high != 0 ? high : Long.compareUnsigned(a.low, b.low);
    }

    /**
     * Compares two integers as unsigned.
     *
     * @param a the first integer
     * @param b the second integer
     * @return the order of {@code a} to {@code b}
     */
    public static int compareUnsigned(Int128 a, Int128 b) {
        int high = Long.compareUnsigned(a.high, b.high);
        return high != 0 ? high : Long.compareUnsigned(a.low, b.low);
    }

    /**
     * Gets the decimal text of the unsigned value.
     *
     * @return the text
     */
    public String toUnsignedString() {
        if (this.high == 0) {
            return Long.toUnsignedString(this.low);
        }
        return toUnsignedBigInteger().toString();
    }

    /**
     * Gets the decimal text of the signed value.
     *
     * @return the text
     */
    @Override
    public String toString() {
        if (this.high == this.low >> 63) {
            return Long.toString(this.low);
        }
        return toBigInteger().toString();
    }
}
