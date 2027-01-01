package io.github.protopacket.types;

import io.github.protopacket.codec.FloatText;

/**
 * A 16-bit float, the value of an {@code f16}, kept as its IEEE 754 bits.
 *
 * <p>It has one NaN and no {@code -0.0}, like every float of the runtime. It is ordered by number,
 * with the NaN last, and it is equal by its bits.
 */
public final class Float16 implements Comparable<Float16> {

    /** The bits of the one NaN. */
    public static final short NAN_BITS = 0x7E00;

    /** The one NaN. */
    public static final Float16 NAN = new Float16(NAN_BITS);

    /** Positive infinity. */
    public static final Float16 INFINITY = new Float16((short) 0x7C00);

    /** Negative infinity. */
    public static final Float16 NEG_INFINITY = new Float16((short) 0xFC00);

    /** The float 0. */
    public static final Float16 ZERO = new Float16((short) 0);

    /** The sign bit. */
    private static final int SIGN_BIT = 0x8000;

    /** The bits of the exponent. */
    private static final int EXP_MASK = 0x7C00;

    /** The number of fraction bits. */
    private static final int FRACTION_BITS = 10;

    /** The exponent bias. */
    private static final int BIAS = 15;

    /** The mask of the fraction bits. */
    private static final int FRACTION_MASK = 0x03FF;

    /** The bits. */
    private final short bits;

    /**
     * Creates a new float of valid {@code bits}.
     *
     * @param bits the bits
     */
    private Float16(short bits) {
        this.bits = bits;
    }

    //
    // Validation
    //

    /**
     * Checks if the {@code bits} are a value, which {@code -0.0} and any NaN but the one NaN are
     * not.
     *
     * @param bits the bits
     * @return whether they are valid
     */
    public static boolean isValidBits(short bits) {
        int unsigned = bits & 0xFFFF;
        if (isNanBits(unsigned)) {
            return bits == NAN_BITS;
        }
        return unsigned != SIGN_BIT;
    }

    /**
     * Checks if the bits are any NaN.
     *
     * @param bits the unsigned bits
     * @return whether they are a NaN
     */
    private static boolean isNanBits(int bits) {
        return (bits & ~SIGN_BIT) > EXP_MASK;
    }

    //
    // Construction
    //

    /**
     * Creates the float of the {@code bits}.
     *
     * @param bits the bits
     * @return the float
     * @throws IllegalArgumentException if the bits are {@code -0.0} or a NaN that isn't the one NaN
     */
    public static Float16 ofBits(short bits) {
        if (!isValidBits(bits)) {
            throw new IllegalArgumentException("not the bits of an f16: " + (bits & 0xFFFF));
        }
        return new Float16(bits);
    }

    /**
     * Creates the float of the {@code bits}, with {@code -0.0} as {@code 0.0} and any NaN as the one
     * NaN.
     *
     * @param bits the bits
     * @return the float
     */
    public static Float16 ofBitsNormalized(short bits) {
        int unsigned = bits & 0xFFFF;
        if (isNanBits(unsigned)) {
            return NAN;
        }
        return unsigned == SIGN_BIT ? ZERO : new Float16(bits);
    }

    /**
     * Creates the float nearest to the {@code value}, with ties to even.
     *
     * <p>A value past the largest float is infinite, and any NaN is the NaN.
     *
     * @param value the value
     * @return the float
     */
    public static Float16 of(double value) {
        if (Double.isNaN(value)) {
            return NAN;
        }
        long bits = Double.doubleToRawLongBits(value);
        int sign = (int) (bits >>> 63) << 15;
        int exp = (int) ((bits >>> 52) & 0x7FF);
        if (exp == 0x7FF) {
            return ofBitsNormalized((short) (sign | EXP_MASK));
        }
        if (exp == 0) {
            return ZERO;
        }
        long significand = (bits & ((1L << 52) - 1)) | (1L << 52);
        return ofBitsNormalized((short) (sign | roundMagnitude(exp - 1023, significand)));
    }

    /**
     * Creates the float nearest to the {@code value}, with ties to even.
     *
     * @param value the value
     * @return the float
     */
    public static Float16 of(float value) {
        return of((double) value);
    }

    /**
     * Gets the bits of the magnitude of {@code significand * 2^(exp - 52)}, rounded with ties to
     * even.
     *
     * <p>The {@code significand} has its 53rd bit set. A subnormal float is a multiple of {@code
     * 2^-24}, and a normal one of {@code 2^(exp - 10)}.
     *
     * @param exp the exponent
     * @param significand the significand
     * @return the bits
     */
    private static int roundMagnitude(int exp, long significand) {
        if (exp > BIAS) {
            return EXP_MASK;
        }
        int minExp = 1 - BIAS;
        int shift = exp >= minExp ? 42 : 28 - exp;
        if (shift > 53) {
            return 0;
        }
        long quotient = significand >>> shift;
        long rest = significand & ((1L << shift) - 1);
        long half = 1L << (shift - 1);
        boolean isUp = rest > half || (rest == half && (quotient & 1) == 1);
        long expBits = exp >= minExp ? (long) (exp - minExp) << FRACTION_BITS : 0;
        return (int) (expBits + quotient + (isUp ? 1 : 0));
    }

    //
    // Properties
    //

    /**
     * Gets the bits.
     *
     * @return the bits
     */
    public short bits() {
        return this.bits;
    }

    /**
     * Checks if the float is the NaN.
     *
     * @return whether it is the NaN
     */
    public boolean isNaN() {
        return this.bits == NAN_BITS;
    }

    /**
     * Checks if the float is neither infinite nor the NaN.
     *
     * @return whether it is finite
     */
    public boolean isFinite() {
        return (this.bits & EXP_MASK) != EXP_MASK;
    }

    /**
     * Checks if the float is less than 0.
     *
     * @return whether it is negative
     */
    public boolean isNegative() {
        return (this.bits & SIGN_BIT) != 0;
    }

    /**
     * Gets the float as a {@code float}, which is exact.
     *
     * @return the value
     */
    public float toFloat() {
        return Float.float16ToFloat(this.bits);
    }

    /**
     * Gets the float as a {@code double}, which is exact.
     *
     * @return the value
     */
    public double toDouble() {
        return Float.float16ToFloat(this.bits);
    }

    /**
     * Gets the shortest {@code double} that is read back as the float. (ex: {@code 0.1})
     *
     * <p>It uses the exact IEEE 754 rounding interval so asymmetric powers of 2 stay minimal.
     *
     * @return the value
     */
    public double toShortestDouble() {
        double value = toDouble();
        if (!Double.isFinite(value) || value == 0.0) {
            return value;
        }
        int magBits = this.bits & 0x7FFF;
        boolean isEven = (magBits & 1) == 0;
        int expField = magBits >>> FRACTION_BITS;
        long frac = magBits & FRACTION_MASK;
        long sig;
        int bitExp;
        if (expField == 0) {
            sig = frac;
            bitExp = 1 - BIAS - FRACTION_BITS;
        } else {
            sig = frac | (1L << FRACTION_BITS);
            bitExp = expField - BIAS - FRACTION_BITS;
        }
        boolean asymmetric = expField > 1 && frac == 0;
        long rVal;
        long dLo;
        long dHi;
        int commonExp;
        if (asymmetric) {
            rVal = sig << 2;
            dLo = 1;
            dHi = 2;
            commonExp = bitExp - 2;
        } else {
            rVal = sig << 1;
            dLo = 1;
            dHi = 1;
            commonExp = bitExp - 1;
        }

        long s = 1;
        if (commonExp >= 0) {
            rVal <<= commonExp;
            dLo <<= commonExp;
            dHi <<= commonExp;
        } else {
            s <<= -commonExp;
        }

        int k = 0;
        long hi = rVal + dHi;
        while (hi > 10 * s || (isEven && hi == 10 * s)) {
            s *= 10;
            k++;
        }
        while (hi < s || (!isEven && hi == s)) {
            rVal *= 10;
            dLo *= 10;
            dHi *= 10;
            hi = rVal + dHi;
            k--;
        }

        long digits = 0;
        while (true) {
            long digit = rVal / s;
            rVal %= s;
            boolean lowOk = isEven ? rVal <= dLo : rVal < dLo;
            boolean highOk = isEven ? rVal + dHi >= s : rVal + dHi > s;
            if (!lowOk && !highOk) {
                digits = digits * 10 + digit;
                rVal *= 10;
                dLo *= 10;
                dHi *= 10;
                k--;
            } else if (lowOk && !highOk) {
                digits = digits * 10 + digit;
                break;
            } else if (!lowOk) {
                digits = digits * 10 + digit + 1;
                break;
            } else {
                long doubled = rVal << 1;
                long chosen;
                if (doubled < s) {
                    chosen = digit;
                } else if (doubled > s) {
                    chosen = digit + 1;
                } else {
                    chosen = digit + (digit & 1);
                }
                digits = digits * 10 + chosen;
                break;
            }
        }
        double mag = k >= 0 ? digits * pow10(k) : digits / pow10(-k);
        return isNegative() ? -mag : mag;
    }

    /**
     * Computes {@code 10.0^exp} for a non-negative {@code exp}.
     *
     * @param exp the exponent
     * @return the power of ten
     */
    private static double pow10(int exp) {
        double result = 1.0;
        double base = 10.0;
        int e = exp;
        while (e > 0) {
            if ((e & 1) != 0) {
                result *= base;
            }
            e >>>= 1;
            if (e > 0) {
                base *= base;
            }
        }
        return result;
    }

    //
    // Order
    //

    /**
     * Gets the key whose unsigned order is the order of the float.
     *
     * @return the key
     */
    private int orderKey() {
        int unsigned = this.bits & 0xFFFF;
        return (unsigned & SIGN_BIT) != 0 ? ~unsigned & 0xFFFF : unsigned | SIGN_BIT;
    }

    /**
     * Compares the floats by number, with the NaN last.
     *
     * @param other the other float
     * @return the order of this float to the other
     */
    @Override
    public int compareTo(Float16 other) {
        return Integer.compare(orderKey(), other.orderKey());
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Float16 float16 && this.bits == float16.bits;
    }

    @Override
    public int hashCode() {
        return this.bits;
    }

    /**
     * Gets the text of the shortest {@code double} of the float.
     *
     * @return the text
     */
    @Override
    public String toString() {
        return FloatText.of(toShortestDouble());
    }
}
