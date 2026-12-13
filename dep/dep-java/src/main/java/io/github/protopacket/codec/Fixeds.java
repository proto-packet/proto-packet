package io.github.protopacket.codec;

import io.github.protopacket.DecodeException;
import io.github.protopacket.DecodeException.Reason;
import io.github.protopacket.EncodeException;
import io.github.protopacket.Writer;
import io.github.protopacket.json.JsonException;
import io.github.protopacket.json.JsonReader;
import io.github.protopacket.json.JsonWriter;
import io.github.protopacket.types.Int128;

import java.math.BigDecimal;
import java.math.BigInteger;
import java.math.RoundingMode;
import java.util.function.UnaryOperator;

/**
 * The functions of the {@code fixed<P, S>} decimals, whose values are a {@code BigDecimal}.
 *
 * <p>A decimal is encoded as its scaled integer, the decimal times {@code 10^S}, which is an
 * {@code i64} when {@code P} is at most 18 and an {@code i128} up to 38. Its text has exactly
 * {@code S} digits after the point. (ex: {@code 12.50})
 */
public final class Fixeds {

    /** The most digits of an {@code i64} decimal. */
    private static final int MAX_LONG_PRECISION = 18;

    /** The most digits of any decimal. */
    private static final int MAX_PRECISION = 38;

    /** The codecs, by their precision and their scale, created when they are first used. */
    private static final Codec<?>[] CODECS =
            new Codec<?>[(MAX_PRECISION + 1) * (MAX_PRECISION + 1)];

    private Fixeds() {}

    /**
     * Gets the codec of a {@code fixed<P, S>}.
     *
     * @param precision the number of digits {@code P}, from 1 to 38
     * @param scale the number of digits after the point {@code S}, from 0 to {@code P}
     * @return the codec
     * @throws IllegalArgumentException if the precision or the scale is out of range
     */
    @SuppressWarnings("unchecked")
    public static Codec<BigDecimal> codec(int precision, int scale) {
        if (precision < 1 || precision > MAX_PRECISION || scale < 0 || scale > precision) {
            throw new IllegalArgumentException("not a fixed<" + precision + ", " + scale + ">");
        }
        int index = precision * (MAX_PRECISION + 1) + scale;
        Codec<?> codec = CODECS[index];
        if (codec == null) {
            codec = new FixedCodec(precision, scale);
            CODECS[index] = codec;
        }
        return (Codec<BigDecimal>) codec;
    }

    /**
     * Checks a decimal fits a {@code fixed<P, S>}, and gets it with the scale {@code S}.
     *
     * @param value the decimal
     * @param precision the number of digits
     * @param scale the number of digits after the point
     * @return the decimal with the scale
     * @throws IllegalArgumentException if the decimal has more digits, before or after the point
     */
    public static BigDecimal check(BigDecimal value, int precision, int scale) {
        BigDecimal scaled = scaledOrNull(value, precision, scale);
        if (scaled == null) {
            throw new IllegalArgumentException(
                    "a decimal with more digits than fixed<" + precision + ", " + scale + ">");
        }
        return scaled;
    }

    /**
     * Gets a checker for a {@code fixed<P, S>}.
     *
     * @param precision the number of digits
     * @param scale the number of digits after the point
     * @return the checker
     */
    public static UnaryOperator<BigDecimal> checker(int precision, int scale) {
        return value -> check(value, precision, scale);
    }

    /**
     * Gets a decimal with the {@code scale}, if it fits a {@code fixed<P, S>}.
     *
     * @param value the decimal
     * @param precision the number of digits
     * @param scale the number of digits after the point
     * @return the decimal with the scale, or {@code null} if it has more digits
     */
    private static BigDecimal scaledOrNull(BigDecimal value, int precision, int scale) {
        if (value.signum() == 0) {
            return BigDecimal.ZERO.setScale(scale, RoundingMode.UNNECESSARY);
        }
        if ((long) value.precision() - (long) value.scale() > (long) precision - (long) scale) {
            return null;
        }
        BigDecimal candidate = value;
        if (candidate.scale() > scale) {
            candidate = candidate.stripTrailingZeros();
            if (candidate.scale() > scale) {
                return null;
            }
        }
        BigDecimal scaled = candidate.setScale(scale, RoundingMode.UNNECESSARY);
        return scaled.precision() <= precision ? scaled : null;
    }

    /**
     * Gets the text of a decimal, with exactly {@code scale} digits after the point.
     *
     * @param value the decimal
     * @param precision the number of digits
     * @param scale the number of digits after the point
     * @return the text
     * @throws EncodeException if the decimal has more digits than the type
     */
    public static String text(BigDecimal value, int precision, int scale) {
        BigDecimal scaled = scaledOrNull(value, precision, scale);
        if (scaled == null) {
            throw new EncodeException(EncodeException.Reason.INVALID_FIXED);
        }
        return scaled.toPlainString();
    }

    /**
     * Parses the text of a decimal, with at most {@code scale} digits after the point.
     *
     * <p>The text is an optional {@code -}, digits, and then an optional {@code .} and digits.
     * Nothing is rounded, so text with more digits after the point is rejected.
     *
     * @param text the text
     * @param precision the number of digits
     * @param scale the number of digits after the point
     * @return the decimal, or {@code null} if the text is not one of the type
     */
    public static BigDecimal parse(String text, int precision, int scale) {
        int start = text.startsWith("-") ? 1 : 0;
        int point = text.indexOf('.', start);
        int integerEnd = point < 0 ? text.length() : point;
        if (!isDigits(text, start, integerEnd)) {
            return null;
        }
        if (point >= 0
                && (point + 1 == text.length()
                        || text.length() - point - 1 > scale
                        || !isDigits(text, point + 1, text.length()))) {
            return null;
        }
        int firstNonZero = start;
        while (firstNonZero < integerEnd && text.charAt(firstNonZero) == '0') {
            firstNonZero++;
        }
        if (integerEnd - firstNonZero > precision - scale) {
            return null;
        }
        String trimmed;
        if (firstNonZero == start) {
            trimmed = text;
        } else {
            String intPart =
                    firstNonZero == integerEnd ? "0" : text.substring(firstNonZero, integerEnd);
            String fracPart = point < 0 ? "" : text.substring(point);
            trimmed = (start == 1 ? "-" : "") + intPart + fracPart;
        }
        return scaledOrNull(new BigDecimal(trimmed), precision, scale);
    }

    /**
     * Checks if the text from the {@code start} to the {@code end} is at least one ASCII digit.
     *
     * @param text the text
     * @param start the start
     * @param end the end
     * @return whether it is digits
     */
    private static boolean isDigits(String text, int start, int end) {
        if (start >= end) {
            return false;
        }
        for (int index = start; index < end; index++) {
            char c = text.charAt(index);
            if (c < '0' || c > '9') {
                return false;
            }
        }
        return true;
    }

    /** The codec of a {@code fixed<P, S>}. */
    private static final class FixedCodec implements Codec<BigDecimal> {

        /** The number of digits. */
        private final int precision;

        /** The number of digits after the point. */
        private final int scale;

        /** Whether the scaled integer is an {@code i64}. */
        private final boolean isLong;

        /** The largest scaled integer, which is {@code P} nines. */
        private final BigInteger max;

        /**
         * Creates the codec of a {@code fixed<P, S>}.
         *
         * @param precision the number of digits
         * @param scale the number of digits after the point
         */
        FixedCodec(int precision, int scale) {
            this.precision = precision;
            this.scale = scale;
            this.isLong = precision <= MAX_LONG_PRECISION;
            this.max = BigInteger.TEN.pow(precision).subtract(BigInteger.ONE);
        }

        @Override
        public int size() {
            return this.isLong ? 8 : 16;
        }

        @Override
        public void encode(BigDecimal value, Writer writer) {
            BigDecimal scaled = scaledOrNull(value, this.precision, this.scale);
            if (scaled == null) {
                throw new EncodeException(EncodeException.Reason.INVALID_FIXED);
            }
            BigInteger integer = scaled.unscaledValue();
            if (this.isLong) {
                writer.writeLong(integer.longValue());
            } else {
                writer.writeInt128(Int128.ofBits(integer));
            }
        }

        @Override
        public BigDecimal decode(byte[] bytes, int start, int end, int levels)
                throws DecodeException {
            Read.checkSize(start, end, size());
            BigInteger integer =
                    this.isLong
                            ? BigInteger.valueOf(Read.u64(bytes, start))
                            : Read.u128(bytes, start).toBigInteger();
            if (integer.abs().compareTo(this.max) > 0) {
                throw new DecodeException(Reason.INVALID_FIXED);
            }
            return new BigDecimal(integer, this.scale);
        }

        @Override
        public int compare(BigDecimal a, BigDecimal b) {
            return a.compareTo(b);
        }

        @Override
        public boolean equal(BigDecimal a, BigDecimal b) {
            return a.compareTo(b) == 0;
        }

        @Override
        public int hash(BigDecimal value) {
            return value.signum() == 0 ? 0 : value.stripTrailingZeros().hashCode();
        }

        @Override
        public void format(BigDecimal value, StringBuilder text) {
            BigDecimal scaled = scaledOrNull(value, this.precision, this.scale);
            text.append(scaled == null ? value.toPlainString() : scaled.toPlainString());
        }

        @Override
        public void writeJson(BigDecimal value, JsonWriter writer) {
            writer.value(text(value, this.precision, this.scale));
        }

        @Override
        public BigDecimal readJson(JsonReader reader) throws JsonException {
            return Json.readFixed(reader, this.precision, this.scale);
        }

        @Override
        public boolean isTextKey() {
            return true;
        }

        @Override
        public String toKey(BigDecimal value) {
            return text(value, this.precision, this.scale);
        }

        @Override
        public BigDecimal fromKey(String key, JsonReader reader) throws JsonException {
            return Json.keyFixed(reader, key, this.precision, this.scale);
        }
    }
}
