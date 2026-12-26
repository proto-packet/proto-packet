package io.github.protopacket.types;

import java.math.BigInteger;

/**
 * A 128-bit float, the value of an {@code f128}, kept as its IEEE 754 bits.
 *
 * <p>It has one NaN and no {@code -0.0}, like every float of the runtime. It is ordered by number,
 * with the NaN last, and it is equal by its bits.
 *
 * <p>Its text is its shortest decimal that is read back as the float, laid out like a {@code
 * double} in JSON. (ex: {@code 0.1}, {@code 1.5e+300}) The math of the text is exact, with
 * integers of any size, so it is slow but never wrong.
 */
public final class Float128 implements Comparable<Float128> {

    /** The high 64 bits of the one NaN, whose low 64 bits are 0. */
    public static final long NAN_HIGH = 0x7FFF_8000_0000_0000L;

    /** The one NaN. */
    public static final Float128 NAN = new Float128(NAN_HIGH, 0);

    /** Positive infinity. */
    public static final Float128 INFINITY = new Float128(0x7FFF_0000_0000_0000L, 0);

    /** Negative infinity. */
    public static final Float128 NEG_INFINITY = new Float128(0xFFFF_0000_0000_0000L, 0);

    /** The float 0. */
    public static final Float128 ZERO = new Float128(0, 0);

    /** The high bits of the exponent. */
    private static final long EXP_MASK = 0x7FFF_0000_0000_0000L;

    /** The number of fraction bits. */
    private static final int FRACTION_BITS = 112;

    /** The exponent bias. */
    private static final int BIAS = 16383;

    /** The exponent of the lowest bit of a subnormal float. ({@code 2^-16494}) */
    private static final int MIN_BIT_EXP = 1 - BIAS - FRACTION_BITS;

    /** The largest exponent of the first digit of a finite float. */
    private static final long MAX_SCI_EXP = 4932;

    /** The exponent of the first digit below which a float is 0. */
    private static final long MIN_SCI_EXP = -4967;

    /** The maximum significant digits retained before folding remaining digits into a sticky 1. */
    private static final int MAX_PARSED_DIGITS = 11_600;

    /** The largest net exponent of parsed text, which any larger one is clamped to. */
    private static final long MAX_PARSED_EXP = 1_000_000L;

    /** The bound on the raw parsed exponent before adding the decimal-point shift. */
    private static final long MAX_RAW_EXP = 1_000_000_000_000L;

    /** The base-10 logarithm of 2. */
    private static final double LOG10_2 = Math.log10(2.0);

    /** The leading significand bit of a normal float. */
    private static final BigInteger NORMAL_BIT = BigInteger.ONE.shiftLeft(FRACTION_BITS);

    /** The magnitude of infinity. */
    private static final BigInteger INFINITE_MAGNITUDE = BigInteger.valueOf(0x7FFF).shiftLeft(112);

    /** The mask of the low 64 bits. */
    private static final BigInteger LOW_MASK =
            BigInteger.ONE.shiftLeft(64).subtract(BigInteger.ONE);

    /** The high 64 bits. */
    private final long high;

    /** The low 64 bits. */
    private final long low;

    /**
     * Creates a new float of valid bits.
     *
     * @param high the high 64 bits
     * @param low the low 64 bits
     */
    private Float128(long high, long low) {
        this.high = high;
        this.low = low;
    }

    //
    // Validation
    //

    /**
     * Checks if the bits are a value, which {@code -0.0} and any NaN but the one NaN are not.
     *
     * @param high the high 64 bits
     * @param low the low 64 bits
     * @return whether they are valid
     */
    public static boolean isValidBits(long high, long low) {
        if (isNanBits(high, low)) {
            return high == NAN_HIGH && low == 0;
        }
        return high != Long.MIN_VALUE || low != 0;
    }

    /**
     * Checks if the bits are any NaN.
     *
     * @param high the high 64 bits
     * @param low the low 64 bits
     * @return whether they are a NaN
     */
    private static boolean isNanBits(long high, long low) {
        long magnitude = high & Long.MAX_VALUE;
        return magnitude > EXP_MASK || (magnitude == EXP_MASK && low != 0);
    }

    //
    // Construction
    //

    /**
     * Creates the float of the bits.
     *
     * @param high the high 64 bits
     * @param low the low 64 bits
     * @return the float
     * @throws IllegalArgumentException if the bits are {@code -0.0} or a NaN that isn't the one NaN
     */
    public static Float128 ofBits(long high, long low) {
        if (!isValidBits(high, low)) {
            throw new IllegalArgumentException("not the bits of an f128");
        }
        return new Float128(high, low);
    }

    /**
     * Creates the float of the bits, with {@code -0.0} as {@code 0.0} and any NaN as the one NaN.
     *
     * @param high the high 64 bits
     * @param low the low 64 bits
     * @return the float
     */
    public static Float128 ofBitsNormalized(long high, long low) {
        if (isNanBits(high, low)) {
            return NAN;
        }
        if (high == Long.MIN_VALUE && low == 0) {
            return ZERO;
        }
        return new Float128(high, low);
    }

    /**
     * Creates the float of the {@code value}, which is exact.
     *
     * <p>Any NaN is the NaN, and {@code -0.0} is {@code 0.0}.
     *
     * @param value the value
     * @return the float
     */
    public static Float128 of(double value) {
        long bits = Double.doubleToRawLongBits(value);
        boolean negative = bits < 0;
        int exp = (int) ((bits >>> 52) & 0x7FF);
        long fraction = bits & ((1L << 52) - 1);
        if (exp == 0x7FF) {
            return fraction != 0 ? NAN : negative ? NEG_INFINITY : INFINITY;
        }
        BigInteger magnitude;
        if (exp == 0) {
            if (fraction == 0) {
                return ZERO;
            }
            int top = 63 - Long.numberOfLeadingZeros(fraction);
            long fractionBits = fraction & ~(1L << top);
            magnitude =
                    BigInteger.valueOf(top - 1074 + BIAS)
                            .shiftLeft(FRACTION_BITS)
                            .or(BigInteger.valueOf(fractionBits).shiftLeft(FRACTION_BITS - top));
        } else {
            magnitude =
                    BigInteger.valueOf(exp - 1023 + BIAS)
                            .shiftLeft(FRACTION_BITS)
                            .or(BigInteger.valueOf(fraction).shiftLeft(60));
        }
        return ofMagnitude(negative, magnitude);
    }

    /**
     * Creates the float of the {@code value}, which is exact.
     *
     * @param value the value
     * @return the float
     */
    public static Float128 of(float value) {
        return of((double) value);
    }

    /**
     * Creates the float of the bits of a magnitude and a sign.
     *
     * @param negative whether the float is negative
     * @param magnitude the bits without the sign
     * @return the float
     */
    private static Float128 ofMagnitude(boolean negative, BigInteger magnitude) {
        long high = magnitude.shiftRight(64).longValue();
        long low = magnitude.and(LOW_MASK).longValue();
        return ofBitsNormalized(negative ? high | Long.MIN_VALUE : high, low);
    }

    //
    // Properties
    //

    /**
     * Gets the high 64 bits.
     *
     * @return the bits
     */
    public long high() {
        return this.high;
    }

    /**
     * Gets the low 64 bits.
     *
     * @return the bits
     */
    public long low() {
        return this.low;
    }

    /**
     * Checks if the float is the NaN.
     *
     * @return whether it is the NaN
     */
    public boolean isNaN() {
        return this.high == NAN_HIGH && this.low == 0;
    }

    /**
     * Checks if the float is neither infinite nor the NaN.
     *
     * @return whether it is finite
     */
    public boolean isFinite() {
        return (this.high & EXP_MASK) != EXP_MASK;
    }

    /**
     * Checks if the float is less than 0.
     *
     * @return whether it is negative
     */
    public boolean isNegative() {
        return this.high < 0;
    }

    /**
     * Gets the integer significand of a finite float, which is the float times {@code
     * 2^-bitExp()} without its sign.
     *
     * @return the significand
     */
    private BigInteger significand() {
        BigInteger fraction =
                BigInteger.valueOf(this.high & 0xFFFF_FFFF_FFFFL)
                        .shiftLeft(64)
                        .or(BigInteger.valueOf(this.low).and(LOW_MASK));
        return exponentBits() == 0 ? fraction : fraction.setBit(FRACTION_BITS);
    }

    /**
     * Gets the exponent of the lowest bit of the significand of a finite float.
     *
     * @return the exponent
     */
    private int bitExp() {
        int exp = exponentBits();
        return exp == 0 ? MIN_BIT_EXP : exp - 1 + MIN_BIT_EXP;
    }

    /**
     * Gets the bits of the exponent.
     *
     * @return the bits
     */
    private int exponentBits() {
        return (int) ((this.high & EXP_MASK) >>> 48);
    }

    //
    // Conversion
    //

    /**
     * Gets the {@code double} nearest to the float, with ties to even.
     *
     * <p>A float past the largest {@code double} is infinite.
     *
     * @return the value
     */
    public double toDouble() {
        long sign = this.high & Long.MIN_VALUE;
        long magnitude;
        if (isNaN()) {
            return Double.NaN;
        } else if (!isFinite()) {
            magnitude = 0x7FF0_0000_0000_0000L;
        } else {
            magnitude = roundToDouble(significand(), bitExp());
        }
        return Double.longBitsToDouble(sign | magnitude);
    }

    /**
     * Gets the bits of the {@code double} magnitude nearest to {@code significand * 2^bitExp}.
     *
     * @param significand the significand
     * @param bitExp the exponent of its lowest bit
     * @return the bits
     */
    private static long roundToDouble(BigInteger significand, int bitExp) {
        if (significand.signum() == 0) {
            return 0;
        }
        int exp = significand.bitLength() - 1 + bitExp;
        if (exp > 1023) {
            return 0x7FF0_0000_0000_0000L;
        }
        int lowExp = Math.max(exp - 52, -1074);
        int shift = lowExp - bitExp;
        if (shift <= 0) {
            return doubleBits(lowExp, significand.shiftLeft(-shift).longValue());
        }
        BigInteger quotient = significand.shiftRight(shift);
        BigInteger rest = significand.subtract(quotient.shiftLeft(shift));
        int order = rest.shiftLeft(1).compareTo(BigInteger.ONE.shiftLeft(shift));
        boolean isUp = order > 0 || (order == 0 && quotient.testBit(0));
        return doubleBits(lowExp, quotient.longValue() + (isUp ? 1 : 0));
    }

    /**
     * Gets the bits of the {@code double} of {@code significand * 2^lowExp}.
     *
     * <p>A normal {@code significand} has its 53rd bit, which adds 1 to the exponent bits.
     *
     * @param lowExp the exponent of the lowest bit
     * @param significand the significand, less than {@code 2^53} or {@code 2^53} from rounding up
     * @return the bits
     */
    private static long doubleBits(int lowExp, long significand) {
        long expBits = (significand >>> 52) != 0 ? (long) (lowExp + 1074) << 52 : 0;
        return expBits + significand;
    }

    //
    // Text
    //

    /**
     * Parses the {@code text} of a float: a decimal number, {@code NaN}, {@code Infinity} or {@code
     * -Infinity}. (ex: {@code -1.25e-3})
     *
     * <p>The float is the nearest to the number, with ties to even, and a number past the largest
     * float is infinite. The number is an optional {@code -}, digits, an optional {@code .} and
     * digits, and an optional exponent. Trailing digits past full precision fold into a sticky
     * digit.
     *
     * @param text the text
     * @return the float
     * @throws NumberFormatException if the text is not a float
     */
    public static Float128 parse(String text) {
        if (text.equals("NaN")) {
            return NAN;
        } else if (text.equals("Infinity")) {
            return INFINITY;
        } else if (text.equals("-Infinity")) {
            return NEG_INFINITY;
        }
        boolean negative = text.startsWith("-");
        int index = negative ? 1 : 0;
        int integerStart = index;
        index = skipDigits(text, index);
        if (index == integerStart) {
            throw notAFloat(text);
        }
        int integerEnd = index;
        int fractionStart = index;
        int fractionEnd = index;
        if (index < text.length() && text.charAt(index) == '.') {
            fractionStart = index + 1;
            index = skipDigits(text, fractionStart);
            if (index == fractionStart) {
                throw notAFloat(text);
            }
            fractionEnd = index;
        }
        long rawExp = 0;
        if (index < text.length()) {
            char e = text.charAt(index);
            if (e != 'e' && e != 'E') {
                throw notAFloat(text);
            }
            index++;
            boolean isExpNegative = false;
            if (index < text.length() && (text.charAt(index) == '-' || text.charAt(index) == '+')) {
                isExpNegative = text.charAt(index) == '-';
                index++;
            }
            int expStart = index;
            index = skipDigits(text, expStart);
            if (index == expStart || index != text.length()) {
                throw notAFloat(text);
            }
            for (int at = expStart; at < index; at++) {
                rawExp = Math.min(rawExp * 10 + (text.charAt(at) - '0'), MAX_RAW_EXP);
            }
            if (isExpNegative) {
                rawExp = -rawExp;
            }
        }

        int intStart = integerStart;
        while (intStart < integerEnd && text.charAt(intStart) == '0') {
            intStart++;
        }
        int fracEnd = fractionEnd;
        while (fracEnd > fractionStart && text.charAt(fracEnd - 1) == '0') {
            fracEnd--;
        }

        int headStart;
        int headEnd;
        int tailStart;
        int tailEnd;
        long shift;
        if (intStart < integerEnd) {
            if (fracEnd > fractionStart) {
                headStart = intStart;
                headEnd = integerEnd;
                tailStart = fractionStart;
                tailEnd = fracEnd;
                shift = -(long) (fracEnd - fractionStart);
            } else {
                int intEnd = integerEnd;
                while (intEnd > intStart && text.charAt(intEnd - 1) == '0') {
                    intEnd--;
                }
                headStart = intStart;
                headEnd = intEnd;
                tailStart = 0;
                tailEnd = 0;
                shift = integerEnd - intEnd;
            }
        } else if (fracEnd > fractionStart) {
            int fracStart = fractionStart;
            while (fracStart < fracEnd && text.charAt(fracStart) == '0') {
                fracStart++;
            }
            headStart = fracStart;
            headEnd = fracEnd;
            tailStart = 0;
            tailEnd = 0;
            shift = -(long) (fracEnd - fractionStart);
        } else {
            return ZERO;
        }

        int headLen = headEnd - headStart;
        int tailLen = tailEnd - tailStart;
        int totalLen = headLen + tailLen;
        String significantText;
        long extraExp;
        if (totalLen <= MAX_PARSED_DIGITS) {
            if (tailLen == 0) {
                significantText = text.substring(headStart, headEnd);
            } else {
                StringBuilder builder = new StringBuilder(totalLen);
                builder.append(text, headStart, headEnd);
                builder.append(text, tailStart, tailEnd);
                significantText = builder.toString();
            }
            extraExp = 0;
        } else {
            StringBuilder builder = new StringBuilder(MAX_PARSED_DIGITS + 1);
            int takeHead = Math.min(headLen, MAX_PARSED_DIGITS);
            builder.append(text, headStart, headStart + takeHead);
            int takeTail = MAX_PARSED_DIGITS - takeHead;
            builder.append(text, tailStart, tailStart + takeTail);
            builder.append('1');
            significantText = builder.toString();
            extraExp = totalLen - (MAX_PARSED_DIGITS + 1);
        }
        long netExp = rawExp + shift + extraExp;
        long exp = Math.max(-MAX_PARSED_EXP, Math.min(MAX_PARSED_EXP, netExp));
        return ofDecimal(negative, new BigInteger(significantText), significantText.length(), exp);
    }

    /**
     * Skips the ASCII digits of the {@code text} from the {@code index}.
     *
     * @param text the text
     * @param index the index
     * @return the index after the digits
     */
    private static int skipDigits(String text, int index) {
        while (index < text.length() && text.charAt(index) >= '0' && text.charAt(index) <= '9') {
            index++;
        }
        return index;
    }

    /**
     * Creates the error of text that is not a float.
     *
     * @param text the text
     * @return the error
     */
    private static NumberFormatException notAFloat(String text) {
        return new NumberFormatException("not an f128: " + text);
    }

    /**
     * Gets the float nearest to {@code digits * 10^exp}, with ties to even.
     *
     * @param negative whether the number is negative
     * @param digits the digits, which aren't 0
     * @param digitCount the number of decimal digits in {@code digits}
     * @param exp the exponent of 10
     * @return the float
     */
    private static Float128 ofDecimal(
            boolean negative, BigInteger digits, int digitCount, long exp) {
        long sciExp = exp + digitCount - 1;
        if (sciExp < MIN_SCI_EXP) {
            return ZERO;
        }
        if (sciExp > MAX_SCI_EXP) {
            return negative ? NEG_INFINITY : INFINITY;
        }
        BigInteger num = digits;
        BigInteger den = BigInteger.ONE;
        if (exp >= 0) {
            num = num.multiply(BigInteger.TEN.pow((int) exp));
        } else {
            den = BigInteger.TEN.pow((int) -exp);
        }
        return ofMagnitude(negative, nearestMagnitude(num, den));
    }

    /**
     * Gets the bits of the magnitude nearest to {@code num / den}, which is in the range of a
     * float.
     *
     * @param num the numerator
     * @param den the denominator
     * @return the bits
     */
    private static BigInteger nearestMagnitude(BigInteger num, BigInteger den) {
        long bitExp = (long) num.bitLength() - den.bitLength() - FRACTION_BITS;
        while (true) {
            bitExp = Math.max(bitExp, MIN_BIT_EXP);
            BigInteger shiftedNum = bitExp >= 0 ? num : num.shiftLeft((int) -bitExp);
            BigInteger shiftedDen = bitExp >= 0 ? den.shiftLeft((int) bitExp) : den;
            BigInteger[] division = shiftedNum.divideAndRemainder(shiftedDen);
            BigInteger quotient = division[0];
            if (quotient.bitLength() > FRACTION_BITS + 1) {
                bitExp++;
            } else if (quotient.bitLength() <= FRACTION_BITS && bitExp > MIN_BIT_EXP) {
                bitExp--;
            } else {
                int order = division[1].shiftLeft(1).compareTo(shiftedDen);
                if (order > 0 || (order == 0 && quotient.testBit(0))) {
                    quotient = quotient.add(BigInteger.ONE);
                }
                long expBits = quotient.bitLength() > FRACTION_BITS ? bitExp - MIN_BIT_EXP : 0;
                BigInteger bits =
                        BigInteger.valueOf(expBits).shiftLeft(FRACTION_BITS).add(quotient);
                return bits.min(INFINITE_MAGNITUDE);
            }
        }
    }

    /**
     * Gets the text of the float: its shortest decimal, laid out like a {@code double} in JSON.
     *
     * <p>A number with its first digit from {@code 1e-5} to {@code 1e15} has no exponent, and a
     * whole one ends with {@code .0}. (ex: {@code 0.00125}, {@code 1200.0}) Any other number has
     * one digit before the point and an exponent. (ex: {@code 1.5e+16}) The NaN is {@code NaN}, and
     * the infinities are {@code Infinity} and {@code -Infinity}.
     *
     * @return the text
     */
    @Override
    public String toString() {
        if (isNaN()) {
            return "NaN";
        }
        if (!isFinite()) {
            return isNegative() ? "-Infinity" : "Infinity";
        }
        BigInteger significand = significand();
        if (significand.signum() == 0) {
            return "0.0";
        }
        String sign = isNegative() ? "-" : "";
        int bitExp = bitExp();
        boolean isEven = !significand.testBit(0);
        boolean asymmetric = significand.equals(NORMAL_BIT) && bitExp > MIN_BIT_EXP;
        BigInteger valNum;
        BigInteger dLoNum;
        BigInteger dHiNum;
        int commonExp;
        if (asymmetric) {
            valNum = significand.shiftLeft(2);
            dLoNum = BigInteger.ONE;
            dHiNum = BigInteger.valueOf(2);
            commonExp = bitExp - 2;
        } else {
            valNum = significand.shiftLeft(1);
            dLoNum = BigInteger.ONE;
            dHiNum = BigInteger.ONE;
            commonExp = bitExp - 1;
        }

        BigInteger hiNum = valNum.add(dHiNum);
        int k = (int) Math.floor((hiNum.bitLength() - 1 + commonExp) * LOG10_2);

        BigInteger rVal = valNum;
        BigInteger dLo = dLoNum;
        BigInteger dHi = dHiNum;
        BigInteger s = BigInteger.ONE;
        if (commonExp >= 0) {
            rVal = rVal.shiftLeft(commonExp);
            dLo = dLo.shiftLeft(commonExp);
            dHi = dHi.shiftLeft(commonExp);
        } else {
            s = s.shiftLeft(-commonExp);
        }
        if (k >= 0) {
            s = s.multiply(BigInteger.TEN.pow(k));
        } else {
            BigInteger pow = BigInteger.TEN.pow(-k);
            rVal = rVal.multiply(pow);
            dLo = dLo.multiply(pow);
            dHi = dHi.multiply(pow);
        }

        while (true) {
            BigInteger hi = rVal.add(dHi);
            BigInteger tenS = s.multiply(BigInteger.TEN);
            int cmpTen = hi.compareTo(tenS);
            if (cmpTen > 0 || (isEven && cmpTen == 0)) {
                s = tenS;
                k++;
                continue;
            }
            int cmpS = hi.compareTo(s);
            if (cmpS < 0 || (!isEven && cmpS == 0)) {
                rVal = rVal.multiply(BigInteger.TEN);
                dLo = dLo.multiply(BigInteger.TEN);
                dHi = dHi.multiply(BigInteger.TEN);
                k--;
                continue;
            }
            break;
        }

        StringBuilder digits = new StringBuilder(36);
        while (true) {
            BigInteger[] divRem = rVal.divideAndRemainder(s);
            int digit = divRem[0].intValue();
            rVal = divRem[1];
            int lowCmp = rVal.compareTo(dLo);
            boolean lowOk = isEven ? lowCmp <= 0 : lowCmp < 0;
            int highCmp = rVal.add(dHi).compareTo(s);
            boolean highOk = isEven ? highCmp >= 0 : highCmp > 0;
            if (!lowOk && !highOk) {
                digits.append((char) ('0' + digit));
                rVal = rVal.multiply(BigInteger.TEN);
                dLo = dLo.multiply(BigInteger.TEN);
                dHi = dHi.multiply(BigInteger.TEN);
                k--;
            } else if (lowOk && !highOk) {
                digits.append((char) ('0' + digit));
                break;
            } else if (!lowOk) {
                digits.append((char) ('0' + digit + 1));
                break;
            } else {
                int cmpMid = rVal.shiftLeft(1).compareTo(s);
                int chosen;
                if (cmpMid < 0) {
                    chosen = digit;
                } else if (cmpMid > 0) {
                    chosen = digit + 1;
                } else {
                    chosen = digit + (digit & 1);
                }
                digits.append((char) ('0' + chosen));
                break;
            }
        }
        int start = 0;
        int end = digits.length();
        while (start < end && digits.charAt(start) == '0') {
            start++;
        }
        while (end > start && digits.charAt(end - 1) == '0') {
            end--;
        }
        long exp = (long) k + (digits.length() - end);
        return sign + text(digits.substring(start, end), exp);
    }

    /**
     * Gets the text of a positive decimal, laid out like a {@code double} in JSON.
     *
     * @param digits the significant digits without leading or trailing zeros
     * @param exp the exponent of 10
     * @return the text
     */
    private static String text(String digits, long exp) {
        long sciExp = exp + digits.length() - 1;
        if (sciExp >= -5 && sciExp <= 15) {
            if (exp >= 0) {
                return digits + "0".repeat((int) exp) + ".0";
            } else if (sciExp >= 0) {
                int point = (int) sciExp + 1;
                return digits.substring(0, point) + "." + digits.substring(point);
            } else {
                return "0." + "0".repeat((int) (-sciExp - 1)) + digits;
            }
        }
        String rest = digits.length() > 1 ? "." + digits.substring(1) : "";
        return digits.charAt(0) + rest + (sciExp >= 0 ? "e+" : "e-") + Math.abs(sciExp);
    }

    //
    // Order
    //

    /**
     * Compares the floats by number, with the NaN last.
     *
     * @param other the other float
     * @return the order of this float to the other
     */
    @Override
    public int compareTo(Float128 other) {
        boolean isNegative = isNegative();
        long aHigh = isNegative ? ~this.high : this.high | Long.MIN_VALUE;
        long aLow = isNegative ? ~this.low : this.low;
        boolean isOtherNegative = other.isNegative();
        long bHigh = isOtherNegative ? ~other.high : other.high | Long.MIN_VALUE;
        long bLow = isOtherNegative ? ~other.low : other.low;
        int order = Long.compareUnsigned(aHigh, bHigh);
        return order != 0 ? order : Long.compareUnsigned(aLow, bLow);
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Float128 float128
                && this.high == float128.high
                && this.low == float128.low;
    }

    @Override
    public int hashCode() {
        return Long.hashCode(this.high) * 31 + Long.hashCode(this.low);
    }
}
