package io.github.protopacket.codec;

import io.github.protopacket.DecodeException;
import io.github.protopacket.EncodeException;
import io.github.protopacket.json.JsonException;
import io.github.protopacket.json.JsonReader;
import io.github.protopacket.json.JsonReader.Token;
import io.github.protopacket.types.Date;
import io.github.protopacket.types.Float128;
import io.github.protopacket.types.Float16;
import io.github.protopacket.types.Int128;
import io.github.protopacket.types.TimeOfDay;

import java.math.BigDecimal;
import java.math.BigInteger;
import java.util.Locale;
import java.util.UUID;

/**
 * The functions that read the JSON of scalars, as the Rust runtime reads them.
 *
 * <p>An integer of up to 32 bits is a number. A larger integer or a time is a string, or a
 * number. A float is a number, {@code "NaN"}, {@code "Infinity"} or {@code "-Infinity"}.
 */
public final class Json {

    /** The largest {@code u64} plus 1. */
    private static final BigInteger U64_LIMIT = BigInteger.ONE.shiftLeft(64);

    /** The smallest {@code i64}. */
    private static final BigInteger I64_MIN = BigInteger.valueOf(Long.MIN_VALUE);

    /**
     * The most digits of a {@code bigint}.
     *
     * <p>A longer one takes so long to convert that it blocks a server.
     */
    private static final int MAX_BIG_INT_DIGITS = 4_300;

    /** The first integer with more than the most digits of a {@code bigint}. */
    private static final BigInteger BIG_INT_LIMIT = BigInteger.TEN.pow(MAX_BIG_INT_DIGITS);

    private Json() {}

    //
    // Integers
    //

    /**
     * Reads an integer of up to 32 bits from a JSON number.
     *
     * @param reader the reader
     * @param min the smallest value
     * @param max the largest value
     * @return the value
     * @throws JsonException if the next value is not an integer in the range
     */
    public static long readInt(JsonReader reader, long min, long max) throws JsonException {
        return checkInt(reader, reader.nextNumber(), min, max);
    }

    /**
     * Reads an integer of up to 32 bits from the key of a JSON object, which is a JSON number.
     *
     * @param reader the reader
     * @param key the key
     * @param min the smallest value
     * @param max the largest value
     * @return the value
     * @throws JsonException if the key is not an integer in the range
     */
    public static long keyInt(JsonReader reader, String key, long min, long max)
            throws JsonException {
        if (!isNumber(key)) {
            throw reader.error("a key that is not a number: " + key);
        }
        return checkInt(reader, key, min, max);
    }

    /**
     * Checks the text of a JSON number is an integer in the range.
     *
     * @param reader the reader
     * @param number the text of the number
     * @param min the smallest value
     * @param max the largest value
     * @return the value
     * @throws JsonException if the number is not an integer in the range
     */
    private static long checkInt(JsonReader reader, String number, long min, long max)
            throws JsonException {
        if (!isInteger(number) || number.equals("-0")) {
            throw reader.error("a number that is not an integer: " + number);
        }
        long value;
        try {
            value = Long.parseLong(number);
        } catch (NumberFormatException e) {
            throw reader.error("an integer out of range: " + number);
        }
        if (value < min || value > max) {
            throw reader.error("an integer out of range: " + number);
        }
        return value;
    }

    /**
     * Checks if the text is a JSON number.
     *
     * @param text the text
     * @return whether it is a number
     */
    private static boolean isNumber(String text) {
        int index = 0;
        int length = text.length();
        if (index < length && text.charAt(index) == '-') {
            index++;
        }
        if (index < length && text.charAt(index) == '0') {
            index++;
        } else {
            index = skipDigits(text, index);
            if (index < 0) {
                return false;
            }
        }
        if (index < length && text.charAt(index) == '.') {
            index = skipDigits(text, index + 1);
            if (index < 0) {
                return false;
            }
        }
        if (index < length && (text.charAt(index) == 'e' || text.charAt(index) == 'E')) {
            index++;
            if (index < length && (text.charAt(index) == '+' || text.charAt(index) == '-')) {
                index++;
            }
            index = skipDigits(text, index);
            if (index < 0) {
                return false;
            }
        }
        return index == length;
    }

    /**
     * Skips the digits of the text from the {@code index}, of which there must be at least one.
     *
     * @param text the text
     * @param index the index
     * @return the index after the digits, or -1 if there are none
     */
    private static int skipDigits(String text, int index) {
        int start = index;
        while (index < text.length() && text.charAt(index) >= '0' && text.charAt(index) <= '9') {
            index++;
        }
        return index == start ? -1 : index;
    }

    /**
     * Checks if the text of a JSON number has no fraction and no exponent.
     *
     * @param number the text
     * @return whether it is an integer
     */
    private static boolean isInteger(String number) {
        for (int index = 0; index < number.length(); index++) {
            char c = number.charAt(index);
            if (c == '.' || c == 'e' || c == 'E') {
                return false;
            }
        }
        return true;
    }

    /**
     * Reads a large integer from a JSON string or a JSON number.
     *
     * @param reader the reader
     * @param isSigned whether the integer is signed
     * @param bits the number of bits: 64 or 128
     * @return the bits of the value
     * @throws JsonException if the next value is not an integer of the type
     */
    private static BigInteger readLarge(JsonReader reader, boolean isSigned, int bits)
            throws JsonException {
        if (reader.peek() == Token.STRING) {
            return parseLarge(reader, reader.nextString(), isSigned, bits);
        }
        String number = reader.nextNumber();
        if (!isInteger(number) || number.equals("-0") || number.length() > 20) {
            throw reader.error("a number that is not an integer: " + number);
        }
        BigInteger value = new BigInteger(number);
        if (value.compareTo(U64_LIMIT) >= 0 || value.compareTo(I64_MIN) < 0) {
            throw reader.error("a number that is not an integer: " + number);
        }
        return checkLarge(reader, value, isSigned, bits, number);
    }

    /**
     * Parses a large integer from its decimal text, with an optional {@code -} when signed.
     *
     * @param reader the reader
     * @param text the text
     * @param isSigned whether the integer is signed
     * @param bits the number of bits: 64 or 128
     * @return the value
     * @throws JsonException if the text is not an integer of the type
     */
    private static BigInteger parseLarge(JsonReader reader, String text, boolean isSigned, int bits)
            throws JsonException {
        boolean negative = isSigned && text.startsWith("-");
        int start = negative ? 1 : 0;
        if (start == text.length()) {
            throw reader.error("not an integer: " + text);
        }
        for (int index = start; index < text.length(); index++) {
            char c = text.charAt(index);
            if (c < '0' || c > '9') {
                throw reader.error("not an integer: " + text);
            }
        }
        int firstNonZero = start;
        while (firstNonZero < text.length() && text.charAt(firstNonZero) == '0') {
            firstNonZero++;
        }
        if (firstNonZero == text.length()) {
            return BigInteger.ZERO;
        }
        int maxDigits = bits == 64 ? 20 : 39;
        if (text.length() - firstNonZero > maxDigits) {
            throw reader.error("an integer out of range: " + text);
        }
        String trimmed = (negative ? "-" : "") + text.substring(firstNonZero);
        return checkLarge(reader, new BigInteger(trimmed), isSigned, bits, text);
    }

    /**
     * Checks a large integer is in the range of its type.
     *
     * @param reader the reader
     * @param value the value
     * @param isSigned whether the integer is signed
     * @param bits the number of bits: 64 or 128
     * @param text the text, for the error
     * @return the value
     * @throws JsonException if the value is out of the range
     */
    private static BigInteger checkLarge(
            JsonReader reader, BigInteger value, boolean isSigned, int bits, String text)
            throws JsonException {
        int length = isSigned ? value.bitLength() + 1 : value.bitLength();
        if ((!isSigned && value.signum() < 0) || length > bits) {
            throw reader.error("an integer out of range: " + text);
        }
        return value;
    }

    /**
     * Reads a {@code u64}.
     *
     * @param reader the reader
     * @return the value
     * @throws JsonException if the next value is not a {@code u64}
     */
    public static long readU64(JsonReader reader) throws JsonException {
        return readLarge(reader, false, 64).longValue();
    }

    /**
     * Reads an {@code i64}.
     *
     * @param reader the reader
     * @return the value
     * @throws JsonException if the next value is not an {@code i64}
     */
    public static long readI64(JsonReader reader) throws JsonException {
        return readLarge(reader, true, 64).longValue();
    }

    /**
     * Reads a {@code u128}.
     *
     * @param reader the reader
     * @return the value
     * @throws JsonException if the next value is not a {@code u128}
     */
    public static Int128 readU128(JsonReader reader) throws JsonException {
        return Int128.ofBits(readLarge(reader, false, 128));
    }

    /**
     * Reads an {@code i128}.
     *
     * @param reader the reader
     * @return the value
     * @throws JsonException if the next value is not an {@code i128}
     */
    public static Int128 readI128(JsonReader reader) throws JsonException {
        return Int128.ofBits(readLarge(reader, true, 128));
    }

    /**
     * Parses a {@code u64} from the key of a JSON object.
     *
     * @param reader the reader
     * @param key the key
     * @return the value
     * @throws JsonException if the key is not a {@code u64}
     */
    public static long keyU64(JsonReader reader, String key) throws JsonException {
        return parseLarge(reader, key, false, 64).longValue();
    }

    /**
     * Parses an {@code i64} from the key of a JSON object.
     *
     * @param reader the reader
     * @param key the key
     * @return the value
     * @throws JsonException if the key is not an {@code i64}
     */
    public static long keyI64(JsonReader reader, String key) throws JsonException {
        return parseLarge(reader, key, true, 64).longValue();
    }

    /**
     * Parses a {@code u128} from the key of a JSON object.
     *
     * @param reader the reader
     * @param key the key
     * @return the value
     * @throws JsonException if the key is not a {@code u128}
     */
    public static Int128 keyU128(JsonReader reader, String key) throws JsonException {
        return Int128.ofBits(parseLarge(reader, key, false, 128));
    }

    /**
     * Parses an {@code i128} from the key of a JSON object.
     *
     * @param reader the reader
     * @param key the key
     * @return the value
     * @throws JsonException if the key is not an {@code i128}
     */
    public static Int128 keyI128(JsonReader reader, String key) throws JsonException {
        return Int128.ofBits(parseLarge(reader, key, true, 128));
    }

    //
    // Floats
    //

    /**
     * Reads a {@code double}.
     *
     * @param reader the reader
     * @return the value
     * @throws JsonException if the next value is not a {@code double}
     */
    public static double readF64(JsonReader reader) throws JsonException {
        if (reader.peek() == Token.STRING) {
            return nonFinite(reader, reader.nextString());
        }
        String number = reader.nextNumber();
        BigInteger integer = integer(number);
        if (integer != null) {
            return integer.signum() >= 0
                    ? unsignedToDouble(integer.longValue())
                    : (double) integer.longValue();
        }
        double value = Double.parseDouble(number);
        if (Double.isInfinite(value)) {
            throw reader.error("a number out of range: " + number);
        }
        return value == 0.0 ? 0.0 : value;
    }

    /**
     * Reads a {@code float}.
     *
     * @param reader the reader
     * @return the value
     * @throws JsonException if the next value is not a {@code float}
     */
    public static float readF32(JsonReader reader) throws JsonException {
        if (reader.peek() == Token.STRING) {
            return (float) nonFinite(reader, reader.nextString());
        }
        String number = reader.nextNumber();
        BigInteger integer = integer(number);
        if (integer != null) {
            return integer.signum() >= 0
                    ? unsignedToFloat(integer.longValue())
                    : (float) integer.longValue();
        }
        double value = Double.parseDouble(number);
        float result = (float) value;
        if (Double.isInfinite(value) || Float.isInfinite(result)) {
            throw reader.error("a number out of range: " + number);
        }
        return result == 0.0f ? 0.0f : result;
    }

    /**
     * Reads an {@code f16}: a number rounded to the nearest one, {@code "NaN"}, {@code
     * "Infinity"} or {@code "-Infinity"}.
     *
     * @param reader the reader
     * @return the value
     * @throws JsonException if the next value is not an {@code f16}, or is a number past the
     *     largest one
     */
    public static Float16 readF16(JsonReader reader) throws JsonException {
        double value = readF64(reader);
        Float16 float16 = Float16.of(value);
        if (Double.isFinite(value) && !float16.isFinite()) {
            throw reader.error("a number out of range: " + value);
        }
        return float16;
    }

    /**
     * Reads an {@code f128}, which is the text of a number, {@code "NaN"}, {@code "Infinity"} or
     * {@code "-Infinity"}.
     *
     * <p>A JSON number is not read, since a number of a JSON reader is a {@code double}, which
     * would lose its precision.
     *
     * @param reader the reader
     * @return the value
     * @throws JsonException if the next value is not the text of an {@code f128}
     */
    public static Float128 readF128(JsonReader reader) throws JsonException {
        String text = reader.nextString();
        try {
            return Float128.parse(text);
        } catch (NumberFormatException e) {
            throw reader.error("not a float: " + text);
        }
    }

    /**
     * Reads a probability, which is a number from 0 to 1.
     *
     * @param reader the reader
     * @return the value
     * @throws JsonException if the next value is not a number from 0 to 1
     */
    public static double readProbability(JsonReader reader) throws JsonException {
        String number = reader.nextNumber();
        BigInteger integer = integer(number);
        double value = integer != null ? integer.doubleValue() : Double.parseDouble(number);
        if (!(value >= 0.0 && value <= 1.0)) {
            throw reader.error("a probability out of range: " + number);
        }
        return value;
    }

    //
    // Decimals
    //

    /**
     * Reads a {@code fixed<P, S>}, which is its text or an integer number.
     *
     * @param reader the reader
     * @param precision the number of digits
     * @param scale the number of digits after the point
     * @return the value
     * @throws JsonException if the next value is not a decimal of the type
     */
    public static BigDecimal readFixed(JsonReader reader, int precision, int scale)
            throws JsonException {
        if (reader.peek() == Token.STRING) {
            return keyFixed(reader, reader.nextString(), precision, scale);
        }
        String number = reader.nextNumber();
        if (integer(number) == null) {
            throw reader.error("a number that is not an integer: " + number);
        }
        return keyFixed(reader, number, precision, scale);
    }

    /**
     * Parses a {@code fixed<P, S>} from its text.
     *
     * @param reader the reader
     * @param text the text
     * @param precision the number of digits
     * @param scale the number of digits after the point
     * @return the value
     * @throws JsonException if the text is not a decimal of the type
     */
    public static BigDecimal keyFixed(JsonReader reader, String text, int precision, int scale)
            throws JsonException {
        BigDecimal value = Fixeds.parse(text, precision, scale);
        if (value == null) {
            throw reader.error("not a fixed<" + precision + ", " + scale + ">: " + text);
        }
        return value;
    }

    /**
     * Reads a {@code bigint}, which is its decimal text or an integer number.
     *
     * @param reader the reader
     * @return the value
     * @throws JsonException if the next value is not an integer
     */
    public static BigInteger readBigInt(JsonReader reader) throws JsonException {
        if (reader.peek() == Token.STRING) {
            return keyBigInt(reader, reader.nextString());
        }
        String number = reader.nextNumber();
        BigInteger value = integer(number);
        if (value == null) {
            throw reader.error("a number that is not an integer: " + number);
        }
        return value;
    }

    /**
     * Parses a {@code bigint} from its decimal text: an optional {@code -} and digits.
     *
     * @param reader the reader
     * @param text the text
     * @return the value
     * @throws JsonException if the text is not an integer, or has too many digits
     */
    public static BigInteger keyBigInt(JsonReader reader, String text) throws JsonException {
        boolean negative = text.startsWith("-");
        int start = negative ? 1 : 0;
        if (start == text.length()) {
            throw reader.error("not an integer: " + text);
        }
        for (int index = start; index < text.length(); index++) {
            char c = text.charAt(index);
            if (c < '0' || c > '9') {
                throw reader.error("not an integer: " + text);
            }
        }
        int firstNonZero = start;
        while (firstNonZero < text.length() && text.charAt(firstNonZero) == '0') {
            firstNonZero++;
        }
        if (firstNonZero == text.length()) {
            return BigInteger.ZERO;
        }
        if (text.length() - firstNonZero > MAX_BIG_INT_DIGITS) {
            throw reader.error("a bigint with too many digits");
        }
        if (firstNonZero == start) {
            return new BigInteger(text);
        }
        return new BigInteger((negative ? "-" : "") + text.substring(firstNonZero));
    }

    /**
     * Gets the decimal text of a {@code bigint}.
     *
     * @param value the value
     * @return the text
     * @throws EncodeException if the value has too many digits
     */
    static String bigIntText(BigInteger value) {
        if (value.abs().compareTo(BIG_INT_LIMIT) >= 0) {
            throw new EncodeException(EncodeException.Reason.TOO_LARGE);
        }
        return value.toString();
    }

    /**
     * Gets the integer of a JSON number that is a {@code u64} or an {@code i64}, which a float
     * is rounded from once.
     *
     * @param number the text of the number
     * @return the integer, or {@code null} if the number is not one
     */
    private static BigInteger integer(String number) {
        if (!isInteger(number) || number.equals("-0") || number.length() > 20) {
            return null;
        }
        BigInteger value = new BigInteger(number);
        if (value.compareTo(U64_LIMIT) >= 0 || value.compareTo(I64_MIN) < 0) {
            return null;
        }
        return value;
    }

    /**
     * Gets the float of the text of a float that isn't finite.
     *
     * @param reader the reader
     * @param text the text
     * @return the value
     * @throws JsonException if the text is not {@code NaN}, {@code Infinity} or
     *     {@code -Infinity}
     */
    private static double nonFinite(JsonReader reader, String text) throws JsonException {
        return switch (text) {
            case "NaN" -> Double.NaN;
            case "Infinity" -> Double.POSITIVE_INFINITY;
            case "-Infinity" -> Double.NEGATIVE_INFINITY;
            default -> throw reader.error("not a float: " + text);
        };
    }

    /**
     * Converts an unsigned {@code long} to the nearest {@code double}.
     *
     * @param value the unsigned value
     * @return the double
     */
    private static double unsignedToDouble(long value) {
        return value >= 0 ? value : 2.0 * ((value >>> 1) | (value & 1));
    }

    /**
     * Converts an unsigned {@code long} to the nearest {@code float}.
     *
     * @param value the unsigned value
     * @return the float
     */
    private static float unsignedToFloat(long value) {
        return value >= 0 ? value : 2.0f * ((value >>> 1) | (value & 1));
    }

    //
    // Text
    //

    /**
     * Reads a {@code char}, which is a string of one character.
     *
     * @param reader the reader
     * @return the code point
     * @throws JsonException if the next value is not a {@code char}
     */
    public static int readChar(JsonReader reader) throws JsonException {
        return keyChar(reader, reader.nextString());
    }

    /**
     * Parses a {@code char} from a string of one character.
     *
     * @param reader the reader
     * @param text the text
     * @return the code point
     * @throws JsonException if the text is not one character
     */
    public static int keyChar(JsonReader reader, String text) throws JsonException {
        if (text.isEmpty() || text.length() != Character.charCount(text.codePointAt(0))) {
            throw reader.error("not one character: " + text);
        }
        int codePoint = text.codePointAt(0);
        if (codePoint >= Character.MIN_SURROGATE && codePoint <= Character.MAX_SURROGATE) {
            throw reader.error("not one character: " + text);
        }
        return codePoint;
    }

    /**
     * Reads a {@code uuid}.
     *
     * @param reader the reader
     * @return the value
     * @throws JsonException if the next value is not a {@code uuid}
     */
    public static UUID readUuid(JsonReader reader) throws JsonException {
        return keyUuid(reader, reader.nextString());
    }

    /**
     * Parses a {@code uuid}: 32 hex digits, alone, in the 8-4-4-4-12 groups, in braces or after
     * {@code urn:uuid:}.
     *
     * @param reader the reader
     * @param text the text
     * @return the value
     * @throws JsonException if the text is not a {@code uuid}
     */
    public static UUID keyUuid(JsonReader reader, String text) throws JsonException {
        String hex = text;
        if (hex.length() == 45
                && hex.substring(0, 9).toLowerCase(Locale.ROOT).equals("urn:uuid:")) {
            hex = hex.substring(9);
        } else if (hex.length() == 38 && hex.charAt(0) == '{' && hex.charAt(37) == '}') {
            hex = hex.substring(1, 37);
        }
        boolean isGrouped = hex.length() == 36;
        if (!isGrouped && hex.length() != 32) {
            throw reader.error("not a uuid: " + text);
        }
        long high = 0;
        long low = 0;
        int digits = 0;
        for (int index = 0; index < hex.length(); index++) {
            char c = hex.charAt(index);
            if (isGrouped && (index == 8 || index == 13 || index == 18 || index == 23)) {
                if (c != '-') {
                    throw reader.error("not a uuid: " + text);
                }
                continue;
            }
            int digit = c > 'f' ? -1 : Character.digit(c, 16);
            if (digit < 0) {
                throw reader.error("not a uuid: " + text);
            }
            if (digits < 16) {
                high = (high << 4) | digit;
            } else {
                low = (low << 4) | digit;
            }
            digits++;
        }
        return new UUID(high, low);
    }

    /**
     * Reads a {@code date}.
     *
     * @param reader the reader
     * @return the days since the epoch
     * @throws JsonException if the next value is not a {@code date}
     */
    public static int readDate(JsonReader reader) throws JsonException {
        return keyDate(reader, reader.nextString());
    }

    /**
     * Parses a {@code date}.
     *
     * @param reader the reader
     * @param text the text
     * @return the days since the epoch
     * @throws JsonException if the text is not a {@code date}
     */
    public static int keyDate(JsonReader reader, String text) throws JsonException {
        try {
            return Date.parse(text).days();
        } catch (IllegalArgumentException e) {
            throw reader.error("not a date: " + text);
        }
    }

    /**
     * Reads a {@code timeofday}.
     *
     * @param reader the reader
     * @return the nanoseconds since midnight
     * @throws JsonException if the next value is not a {@code timeofday}
     */
    public static long readTimeOfDay(JsonReader reader) throws JsonException {
        return keyTimeOfDay(reader, reader.nextString());
    }

    /**
     * Parses a {@code timeofday}.
     *
     * @param reader the reader
     * @param text the text
     * @return the nanoseconds since midnight
     * @throws JsonException if the text is not a {@code timeofday}
     */
    public static long keyTimeOfDay(JsonReader reader, String text) throws JsonException {
        try {
            return TimeOfDay.parse(text).nanos();
        } catch (IllegalArgumentException e) {
            throw reader.error("not a time of day: " + text);
        }
    }

    //
    // Bytes
    //

    /**
     * Reads bytes from padded base-64 text.
     *
     * @param reader the reader
     * @return the bytes
     * @throws JsonException if the next value is not padded base-64 text
     */
    public static byte[] readBase64(JsonReader reader) throws JsonException {
        String text = reader.nextString();
        byte[] bytes = Base64.decode(text);
        if (bytes == null) {
            throw reader.error("not base-64 text: " + text);
        }
        return bytes;
    }

    //
    // Names
    //

    /**
     * Parses a tag number from its text: digits with no leading 0, from 1 to 65535.
     *
     * @param text the text
     * @return the tag number, or 0 if the text is not one
     */
    public static int parseTag(String text) {
        int length = text.length();
        if (length == 0 || length > 5 || text.charAt(0) == '0') {
            return 0;
        }
        int tag = 0;
        for (int index = 0; index < length; index++) {
            char c = text.charAt(index);
            if (c < '0' || c > '9') {
                return 0;
            }
            tag = 10 * tag + (c - '0');
        }
        return tag <= 0xFFFF ? tag : 0;
    }

    /**
     * Reads the tag number of an enum from a JSON number.
     *
     * @param reader the reader
     * @return the tag number
     * @throws JsonException if the next value is not a tag number
     */
    public static int readTagNumber(JsonReader reader) throws JsonException {
        String number = reader.nextNumber();
        if (!isInteger(number) || number.startsWith("-")) {
            throw reader.error("not a tag number: " + number);
        }
        int tag = number.length() > 5 ? 0 : Integer.parseInt(number);
        if (tag < 1 || tag > 0xFFFF) {
            throw reader.error("not a tag number: " + number);
        }
        return tag;
    }

    /**
     * Marks a required field as read, which it mustn't be yet.
     *
     * @param reader the reader
     * @param name the name of the field
     * @param seen the bits of the fields read before
     * @param bit the bit of the field
     * @return the bits of the fields read, with the field's bit
     * @throws JsonException if the field was read before
     */
    public static long seen(JsonReader reader, String name, long seen, long bit)
            throws JsonException {
        if ((seen & bit) != 0) {
            throw repeatedField(reader, name);
        }
        return seen | bit;
    }

    /**
     * Starts reading the element of a field, in the JSON array of a struct's fields.
     *
     * @param reader the reader
     * @param name the name of the field
     * @throws JsonException if the array has no more elements
     */
    public static void element(JsonReader reader, String name) throws JsonException {
        if (!reader.hasNext()) {
            throw missingField(reader, name);
        }
    }

    /**
     * Reads a value from the base-64 text of its encoding, as a field or a case by tag number.
     *
     * @param <T> the type of the value
     * @param reader the reader
     * @param codec the codec of the value
     * @return the value
     * @throws JsonException if the next value is not base-64 text of an encoding of a value
     */
    public static <T> T decodeBytes(JsonReader reader, Codec<T> codec) throws JsonException {
        byte[] bytes = readBase64(reader);
        try {
            return codec.decode(bytes, 0, bytes.length, reader.levelsLeft());
        } catch (DecodeException error) {
            throw reader.error("an invalid encoding: " + error.getMessage());
        }
    }

    /**
     * Reads the empty base-64 text of a case without a value, by tag number.
     *
     * @param reader the reader
     * @throws JsonException if the next value is not empty text
     */
    public static void readEmptyBytes(JsonReader reader) throws JsonException {
        if (readBase64(reader).length != 0) {
            throw reader.error("a case without a value with bytes");
        }
    }

    //
    // Variants
    //

    /**
     * Reads the name of the case of a variant object, which has one name.
     *
     * @param reader the reader, after the start of the object
     * @return the name
     * @throws JsonException if the object is empty
     */
    public static String caseName(JsonReader reader) throws JsonException {
        if (!reader.hasNext()) {
            throw reader.error("a variant without a case");
        }
        return reader.nextName();
    }

    /**
     * Ends a variant object after its case.
     *
     * @param reader the reader, after the value of the case
     * @throws JsonException if the object has another name
     */
    public static void endCase(JsonReader reader) throws JsonException {
        if (reader.hasNext()) {
            throw reader.error("a variant with more than one case");
        }
        reader.endObject();
    }

    /**
     * Gets the tag number of a case the variant doesn't know.
     *
     * @param reader the reader
     * @param name the name of the case
     * @return the tag number
     * @throws JsonException if the name is not a tag number
     */
    public static int unrecognizedTag(JsonReader reader, String name) throws JsonException {
        int tag = parseTag(name);
        if (tag == 0) {
            throw unknownCase(reader, name);
        }
        return tag;
    }

    /**
     * Creates the error of a repeated field.
     *
     * @param reader the reader
     * @param name the name of the field
     * @return the error
     */
    public static JsonException repeatedField(JsonReader reader, String name) {
        return reader.error("a repeated field `" + name + "`");
    }

    /**
     * Creates the error of a missing field.
     *
     * @param reader the reader
     * @param name the name of the field
     * @return the error
     */
    public static JsonException missingField(JsonReader reader, String name) {
        return reader.error("a missing field `" + name + "`");
    }

    /**
     * Creates the error of an unknown case.
     *
     * @param reader the reader
     * @param name the name of the case
     * @return the error
     */
    public static JsonException unknownCase(JsonReader reader, String name) {
        return reader.error("an unknown case `" + name + "`");
    }
}
