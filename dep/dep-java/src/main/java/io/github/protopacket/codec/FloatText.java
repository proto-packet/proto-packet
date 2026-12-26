package io.github.protopacket.codec;

import java.math.BigDecimal;
import java.math.MathContext;
import java.math.RoundingMode;

/**
 * The functions that get the shortest decimal text of a float that reads back the same.
 *
 * <p>Java 19 and newer have such a text. An older version of Android can have more digits than
 * needed, or not the closest ones.
 */
public final class FloatText {

    /** Whether the platform has the shortest text. */
    private static final boolean HAS_SHORTEST =
            Float.toString(Float.MIN_NORMAL).equals("1.1754944E-38")
                    && Double.toString(2e23).equals("2.0E23");

    private FloatText() {}

    /**
     * Gets the shortest text of a {@code float}, in the form of {@link Float#toString(float)}.
     *
     * @param value the value
     * @return the text
     */
    public static String of(float value) {
        String text = Float.toString(value);
        return HAS_SHORTEST ? text : shorten(value, text, true);
    }

    /**
     * Gets the shortest text of a {@code double}, in the form of {@link Double#toString(double)}.
     *
     * @param value the value
     * @return the text
     */
    public static String of(double value) {
        String text = Double.toString(value);
        return HAS_SHORTEST ? text : shorten(value, text, false);
    }

    /**
     * Gets the shortest text of a float from another text of it.
     *
     * @param value the value
     * @param text a text that reads back as the value
     * @param isFloat whether the value is a {@code float} and not a {@code double}
     * @return the shortest text, in the form of Java
     */
    public static String shorten(double value, String text, boolean isFloat) {
        if (value == 0 || Double.isNaN(value) || Double.isInfinite(value)) {
            return text;
        }
        double size = Math.abs(value);
        BigDecimal exact = new BigDecimal(size);
        // a text with fewer digits also reads back with a `0` after it, so the first that doesn't
        // read back ends the search
        BigDecimal shortest = new BigDecimal(text).abs();
        for (int digits = Math.max(shortest.precision(), 2); digits >= 2; digits--) {
            BigDecimal closest = closest(size, exact, digits, isFloat);
            if (closest == null) {
                break;
            }
            shortest = closest;
        }
        return (value < 0 ? "-" : "") + format(shortest.stripTrailingZeros());
    }

    /**
     * Gets the closest decimal with a number of digits that reads back as a float.
     *
     * @param size the float, which is above 0
     * @param exact the exact value of the float
     * @param digits the number of digits
     * @param isFloat whether the float is a {@code float} and not a {@code double}
     * @return the decimal, or {@code null} if none reads back as the float
     */
    private static BigDecimal closest(double size, BigDecimal exact, int digits, boolean isFloat) {
        BigDecimal low = exact.round(new MathContext(digits, RoundingMode.DOWN));
        BigDecimal high = exact.round(new MathContext(digits, RoundingMode.UP));
        boolean isLow = read(low, isFloat) == size;
        boolean isHigh = read(high, isFloat) == size;
        if (isLow && isHigh) {
            int order = exact.subtract(low).compareTo(high.subtract(exact));
            boolean isEven = !low.unscaledValue().testBit(0);
            return order < 0 || order == 0 && isEven ? low : high;
        }
        return isLow ? low : isHigh ? high : null;
    }

    /**
     * Reads a decimal as a float.
     *
     * @param decimal the decimal
     * @param isFloat whether it is read as a {@code float} and not as a {@code double}
     * @return the float
     */
    private static double read(BigDecimal decimal, boolean isFloat) {
        String text = decimal.toString();
        return isFloat ? Float.parseFloat(text) : Double.parseDouble(text);
    }

    /**
     * Formats a decimal like Java formats a float.
     *
     * @param decimal the decimal, which is above 0 and has no `0` at its end
     * @return the text
     */
    private static String format(BigDecimal decimal) {
        String digits = decimal.unscaledValue().toString();
        int exponent = digits.length() - 1 - decimal.scale();
        if (exponent >= -3 && exponent < 7) {
            String plain = decimal.toPlainString();
            return plain.indexOf('.') < 0 ? plain + ".0" : plain;
        }
        String fraction = digits.length() == 1 ? "0" : digits.substring(1);
        return digits.charAt(0) + "." + fraction + "E" + exponent;
    }
}
