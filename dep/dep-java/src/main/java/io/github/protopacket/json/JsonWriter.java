package io.github.protopacket.json;

import io.github.protopacket.codec.FloatText;

import java.math.BigDecimal;
import java.math.MathContext;
import java.util.Arrays;
import java.util.Base64;

/**
 * A writer of compact JSON text.
 *
 * <p>The text is the same as the Rust runtime writes: no spaces, strings with only the escapes
 * JSON needs, and floats in their shortest form that reads back the same.
 */
public final class JsonWriter {

    /** The state at the start, or after the start of an object or an array. */
    private static final int EMPTY = 0;

    /** The state after a value, which a comma comes after. */
    private static final int VALUE = 1;

    /** The state after the name of an object entry. */
    private static final int NAME = 2;

    /** The hex digits of an escaped control character. */
    private static final char[] HEX = "0123456789abcdef".toCharArray();

    /** The text. */
    private final StringBuilder text;

    /** The state. */
    private int state;

    /** Creates a new JSON writer. */
    public JsonWriter() {
        this.text = new StringBuilder();
    }

    /**
     * Gets the text written.
     *
     * @return the text
     */
    @Override
    public String toString() {
        return this.text.toString();
    }

    /** Starts a value, with a comma if a value came before it. */
    private void startValue() {
        if (this.state == VALUE) {
            this.text.append(',');
        }
        this.state = VALUE;
    }

    /** Starts an object. */
    public void beginObject() {
        startValue();
        this.text.append('{');
        this.state = EMPTY;
    }

    /** Ends an object. */
    public void endObject() {
        this.text.append('}');
        this.state = VALUE;
    }

    /** Starts an array. */
    public void beginArray() {
        startValue();
        this.text.append('[');
        this.state = EMPTY;
    }

    /** Ends an array. */
    public void endArray() {
        this.text.append(']');
        this.state = VALUE;
    }

    /**
     * Writes the name of an object entry, which its value comes after.
     *
     * @param name the name
     */
    public void name(String name) {
        startValue();
        appendString(name);
        this.text.append(':');
        this.state = NAME;
    }

    /** Writes a {@code null}. */
    public void nullValue() {
        startValue();
        this.text.append("null");
    }

    /**
     * Writes a {@code bool}.
     *
     * @param value the value
     */
    public void value(boolean value) {
        startValue();
        this.text.append(value);
    }

    /**
     * Writes an integer as a number.
     *
     * @param value the value
     */
    public void value(long value) {
        startValue();
        this.text.append(value);
    }

    /**
     * Writes a string.
     *
     * @param value the value
     */
    public void value(String value) {
        startValue();
        appendString(value);
    }

    /**
     * Writes a {@code float}, as a number if it is finite, or else as {@code "NaN"},
     * {@code "Infinity"} or {@code "-Infinity"}.
     *
     * @param value the value
     */
    public void value(float value) {
        if (Float.isFinite(value)) {
            startValue();
            String java = FloatText.of(value);
            if (value != 0 && Math.abs(value) < Float.MIN_NORMAL) {
                String digit = roundToDigit(value);
                java = Float.parseFloat(digit) == value ? digit : java;
            }
            appendNumber(java, true);
        } else {
            nonFinite(value);
        }
    }

    /**
     * Writes a {@code double}, as a number if it is finite, or else as {@code "NaN"},
     * {@code "Infinity"} or {@code "-Infinity"}.
     *
     * @param value the value
     */
    public void value(double value) {
        if (Double.isFinite(value)) {
            startValue();
            String java = FloatText.of(value);
            if (value != 0 && Math.abs(value) < Double.MIN_NORMAL) {
                String digit = roundToDigit(value);
                java = Double.parseDouble(digit) == value ? digit : java;
            }
            appendNumber(java, false);
        } else {
            nonFinite(value);
        }
    }

    /**
     * Writes bytes as padded base-64 text.
     *
     * @param bytes the bytes
     * @param offset the offset of the first byte
     * @param length the number of bytes
     */
    public void base64(byte[] bytes, int offset, int length) {
        startValue();
        byte[] encoded =
                Base64.getEncoder()
                        .encode(
                                offset == 0 && length == bytes.length
                                        ? bytes
                                        : Arrays.copyOfRange(bytes, offset, offset + length));
        this.text.append('"');
        for (byte b : encoded) {
            this.text.append((char) b);
        }
        this.text.append('"');
    }

    /**
     * Writes a float that isn't finite.
     *
     * @param value the value
     */
    private void nonFinite(double value) {
        if (Double.isNaN(value)) {
            value("NaN");
        } else {
            value(value > 0 ? "Infinity" : "-Infinity");
        }
    }

    /**
     * Gets the text of a subnormal float rounded to one digit.
     *
     * <p>Java writes at least two digits, but one can be enough to read back a subnormal float. The
     * Rust runtime writes {@code 5e-324} where Java writes {@code 4.9E-324}.
     *
     * @param value the value
     * @return the text
     */
    private static String roundToDigit(double value) {
        return new BigDecimal(value).round(new MathContext(1)).toString();
    }

    /**
     * Appends a finite float, from its shortest decimal text, in the form of the Rust runtime.
     *
     * <p>Java and the Rust runtime pick the same digits, except for the ones of
     * {@link #roundToDigit}. The Rust runtime writes a {@code double} from {@code 1e-5} to less
     * than {@code 1e16}, and a {@code float} from {@code 1e-6} to less than {@code 1e13}, with a
     * decimal point and no exponent, and other values as {@code 1.25e+20} or {@code 3e-7}.
     *
     * @param java the text of the float from Java
     * @param isFloat whether the float is a {@code float} and not a {@code double}
     */
    private void appendNumber(String java, boolean isFloat) {
        int index = 0;
        if (java.charAt(0) == '-') {
            this.text.append('-');
            index = 1;
        }
        char[] digits = new char[java.length()];
        int count = 0;
        int point = 0;
        int exponent = 0;
        boolean isAfterPoint = false;
        for (; index < java.length(); index++) {
            char c = java.charAt(index);
            if (c == '.') {
                isAfterPoint = true;
            } else if (c == 'E') {
                exponent = Integer.parseInt(java, index + 1, java.length(), 10);
                break;
            } else if (c != '0' || count != 0) {
                digits[count++] = c;
                if (!isAfterPoint) {
                    point++;
                }
            } else if (isAfterPoint) {
                point--;
            }
        }
        while (count > 1 && digits[count - 1] == '0') {
            count--;
        }
        if (count == 0) {
            this.text.append("0.0");
            return;
        }
        point += exponent;
        int scientific = point - 1;
        if (scientific >= (isFloat ? -6 : -5) && scientific < (isFloat ? 13 : 16)) {
            if (point <= 0) {
                this.text.append("0.").append("0".repeat(-point)).append(digits, 0, count);
            } else if (point >= count) {
                this.text.append(digits, 0, count);
                this.text.append("0".repeat(point - count)).append(".0");
            } else {
                this.text.append(digits, 0, point).append('.');
                this.text.append(digits, point, count - point);
            }
        } else {
            this.text.append(digits[0]);
            if (count > 1) {
                this.text.append('.').append(digits, 1, count - 1);
            }
            this.text.append(scientific < 0 ? "e-" : "e+").append(Math.abs(scientific));
        }
    }

    /**
     * Appends a quoted string, with the escapes JSON needs.
     *
     * @param value the string
     */
    private void appendString(String value) {
        StringBuilder text = this.text;
        text.append('"');
        int start = 0;
        int length = value.length();
        for (int index = 0; index < length; index++) {
            char c = value.charAt(index);
            if (c >= 0x20 && c != '"' && c != '\\') {
                continue;
            }
            text.append(value, start, index);
            start = index + 1;
            switch (c) {
                case '"' -> text.append("\\\"");
                case '\\' -> text.append("\\\\");
                case '\b' -> text.append("\\b");
                case '\f' -> text.append("\\f");
                case '\n' -> text.append("\\n");
                case '\r' -> text.append("\\r");
                case '\t' -> text.append("\\t");
                default -> text.append("\\u00").append(HEX[c >> 4]).append(HEX[c & 0xF]);
            }
        }
        text.append(value, start, length).append('"');
    }
}
