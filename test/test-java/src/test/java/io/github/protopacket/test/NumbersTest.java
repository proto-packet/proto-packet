package io.github.protopacket.test;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.github.protopacket.DecodeException;
import io.github.protopacket.EncodeException;
import io.github.protopacket.Writer;
import io.github.protopacket.codec.Codec;
import io.github.protopacket.codec.Containers;
import io.github.protopacket.codec.Fixeds;
import io.github.protopacket.codec.FloatText;
import io.github.protopacket.codec.Json;
import io.github.protopacket.codec.Lists;
import io.github.protopacket.codec.Scalars;
import io.github.protopacket.json.JsonException;
import io.github.protopacket.json.JsonReader;
import io.github.protopacket.json.JsonWriter;
import io.github.protopacket.types.Bitset;
import io.github.protopacket.types.Float128;
import io.github.protopacket.types.Float16;
import io.github.protopacket.types.Probability16;
import io.github.protopacket.types.Probability32;
import io.github.protopacket.types.Probability8;

import numbers.big_ints.BigIntMessage;
import numbers.fixed.FixedCase;
import numbers.fixed.FixedFields;
import numbers.fixed.FixedMessage;
import numbers.fixed.Prices;
import numbers.floats.FloatMessage;
import numbers.probabilities.ProbabilityMessage;

import org.junit.jupiter.api.Test;

import java.math.BigDecimal;
import java.math.BigInteger;
import java.math.MathContext;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.Set;

/** Tests the runtime types of the newer numbers: the floats, the decimals, the probabilities. */
class NumbersTest {

    /** The hex text of bytes. */
    private static final HexFormat HEX = HexFormat.of();

    /** The high bits of the {@code f128} 1. */
    private static final long QUAD_ONE = 0x3FFF_0000_0000_0000L;

    /** The largest {@code f128}. */
    private static final Float128 QUAD_MAX = Float128.ofBits(0x7FFE_FFFF_FFFF_FFFFL, -1);

    /**
     * Creates the {@code f16} of the {@code bits}.
     *
     * @param bits the bits
     * @return the float
     */
    private static Float16 half(int bits) {
        return Float16.ofBits((short) bits);
    }

    /**
     * Writes the JSON of a value with its codec.
     *
     * @param <T> the type of the value
     * @param codec the codec
     * @param value the value
     * @return the JSON text
     */
    private static <T> String toJson(Codec<T> codec, T value) {
        JsonWriter writer = new JsonWriter();
        codec.writeJson(value, writer);
        return writer.toString();
    }

    /**
     * Reads a value from its JSON with its codec.
     *
     * @param <T> the type of the value
     * @param codec the codec
     * @param json the JSON text
     * @return the value
     */
    private static <T> T fromJson(Codec<T> codec, String json) throws JsonException {
        JsonReader reader = new JsonReader(json);
        T value = codec.readJson(reader);
        reader.end();
        return value;
    }

    /**
     * Encodes a value with its codec.
     *
     * @param <T> the type of the value
     * @param codec the codec
     * @param value the value
     * @return the hex text of the bytes
     */
    private static <T> String encode(Codec<T> codec, T value) {
        Writer writer = new Writer();
        codec.encode(value, writer);
        return HEX.formatHex(writer.toByteArray());
    }

    /**
     * Decodes a value with its codec.
     *
     * @param <T> the type of the value
     * @param codec the codec
     * @param hex the hex text of the bytes
     * @return the value
     */
    private static <T> T decode(Codec<T> codec, String hex) throws DecodeException {
        byte[] bytes = HEX.parseHex(hex);
        return codec.decode(bytes, 0, bytes.length, 64);
    }

    /**
     * Checks that the {@code values} are in increasing order by the {@code codec}.
     *
     * @param <T> the type of the values
     * @param codec the codec
     * @param values the values
     */
    private static <T> void assertIncreasing(Codec<T> codec, List<T> values) {
        for (int index = 1; index < values.size(); index++) {
            T a = values.get(index - 1);
            T b = values.get(index);
            assertTrue(codec.compare(a, b) < 0, a + " < " + b);
            assertTrue(codec.compare(b, a) > 0, b + " > " + a);
        }
    }

    //
    // f16
    //

    /** Checks the text of old versions of Android, which starts from one that is too long. */
    @Test
    void shortestTextOfFloats() {
        Random random = new Random(1);
        for (int index = 0; index < 20_000; index++) {
            // a power of two has a float below it that is closer than the one above it
            double power = Math.scalb(1.0, index % 2046 - 1022);
            double any = Double.longBitsToDouble(random.nextLong());
            for (double value : new double[] {power, any, random.nextInt(100_000) / 100.0}) {
                if (Double.isFinite(value)) {
                    String text = new BigDecimal(value).round(new MathContext(17)).toString();
                    assertEquals(Double.toString(value), FloatText.shorten(value, text, false));
                }
            }
            float small = Float.intBitsToFloat(random.nextInt());
            if (Float.isFinite(small)) {
                String text = new BigDecimal(small).round(new MathContext(9)).toString();
                assertEquals(Float.toString(small), FloatText.shorten(small, text, true));
            }
        }
        assertEquals(
                "4.9E-324", FloatText.shorten(Double.MIN_VALUE, "4.9406564584124654E-324", false));
        assertEquals("1.1754944E-38", FloatText.shorten(Float.MIN_NORMAL, "1.17549435E-38", true));
        assertEquals("NaN", FloatText.shorten(Double.NaN, "NaN", false));
        assertEquals("-0.0", FloatText.shorten(-0.0, "-0.0", false));
    }

    @Test
    void halfConversions() {
        // the nearest `f16`, with ties to even
        Object[][] cases = {
            {1.0, 0x3C00},
            {-2.0, 0xC000},
            {0.1, 0x2E66},
            {65504.0, 0x7BFF},
            {65519.99, 0x7BFF},
            {65520.0, 0x7C00},
            {1e10, 0x7C00},
            {-1e10, 0xFC00},
            {0x1p-24, 0x0001},
            {0x1p-25, 0x0000},
            {0x1p-25 * 1.000001, 0x0001},
            {3 * 0x1p-25, 0x0002},
            {0x1p-14, 0x0400},
            {0x1p-14 - 0x1p-24, 0x03FF},
            {1.0 + 0x1p-11, 0x3C00},
            {1.0 + 3 * 0x1p-11, 0x3C02},
            {-0.0, 0x0000},
            {Double.NaN, 0x7E00},
            {Double.POSITIVE_INFINITY, 0x7C00},
            {Double.NEGATIVE_INFINITY, 0xFC00},
            {1e-300, 0x0000},
        };
        for (Object[] test : cases) {
            assertEquals((short) (int) test[1], Float16.of((double) test[0]).bits(), "" + test[0]);
        }

        // an `f16` is exact as a `float` and a `double`, and read back from its shortest `double`
        for (int bits = 0; bits <= 0xFFFF; bits++) {
            if (!Float16.isValidBits((short) bits)) {
                continue;
            }
            Float16 value = half(bits);
            assertEquals(value, Float16.of(value.toDouble()), "" + bits);
            assertEquals(value, Float16.of(value.toFloat()), "" + bits);
            assertEquals(value, Float16.of(value.toShortestDouble()), "" + bits);
        }
        assertEquals(0.1, half(0x2E66).toShortestDouble());
        assertEquals(65500.0, half(0x7BFF).toShortestDouble());
        assertEquals(1.001, half(0x3C01).toShortestDouble());
        assertEquals(6e-8, half(0x0001).toShortestDouble());
        // asymmetric power of 2 uses exact IEEE 754 interval
        assertEquals(0.01563, half(0x2400).toShortestDouble());
    }

    @Test
    void halfValidationAndOrder() {
        // `-0.0` and any NaN but the one NaN aren't values
        Object[][] cases = {
            {0x0000, true},
            {0x8000, false},
            {0x7C00, true},
            {0x7E00, true},
            {0x7E01, false},
            {0x7C01, false},
            {0xFE00, false},
            {0x8001, true},
        };
        for (Object[] test : cases) {
            assertEquals(test[1], Float16.isValidBits((short) (int) test[0]), "" + test[0]);
        }
        assertEquals(Float16.ZERO, Float16.ofBitsNormalized((short) 0x8000));
        assertEquals(Float16.NAN, Float16.ofBitsNormalized((short) 0xFE01));
        assertThrows(IllegalArgumentException.class, () -> half(0x8000));
        DecodeException error =
                assertThrows(DecodeException.class, () -> decode(Scalars.F16, "0080"));
        assertEquals(DecodeException.Reason.INVALID_FLOAT, error.reason());

        // an `f16` is ordered by number, with the NaN last
        assertIncreasing(
                Scalars.F16,
                List.of(
                        Float16.NEG_INFINITY,
                        half(0xBC00),
                        half(0x8001),
                        half(0x0000),
                        half(0x0001),
                        Float16.INFINITY,
                        Float16.NAN));
    }

    @Test
    void halfJson() throws Exception {
        // a number of its shortest decimal, or the name of a float that isn't finite
        assertEquals("65500.0", toJson(Scalars.F16, half(0x7BFF)));
        assertEquals("6e-8", toJson(Scalars.F16, half(0x0001)));
        assertEquals("\"NaN\"", toJson(Scalars.F16, Float16.NAN));
        assertEquals("\"-Infinity\"", toJson(Scalars.F16, Float16.NEG_INFINITY));

        // a number is read as the nearest `f16`, and one past the largest is rejected
        assertEquals(half(0x2E66), fromJson(Scalars.F16, "0.1000001"));
        assertEquals(half(0x7BFF), fromJson(Scalars.F16, "65519"));
        assertThrows(JsonException.class, () -> fromJson(Scalars.F16, "65520"));
        assertThrows(JsonException.class, () -> fromJson(Scalars.F16, "1e300"));
        assertEquals(Float16.INFINITY, fromJson(Scalars.F16, "\"Infinity\""));
    }

    //
    // f128
    //

    @Test
    void quadConversions() {
        // a `double` is exact as an `f128`
        Object[][] cases = {
            {1.0, QUAD_ONE, 0L},
            {-1.0, QUAD_ONE | Long.MIN_VALUE, 0L},
            {0.5, 0x3FFE_0000_0000_0000L, 0L},
            {-0.0, 0L, 0L},
            {Double.NaN, Float128.NAN_HIGH, 0L},
            {Double.POSITIVE_INFINITY, 0x7FFF_0000_0000_0000L, 0L},
            {Double.MIN_VALUE, (long) (16383 - 1074) << 48, 0L},
            {Double.MAX_VALUE, 0x43FE_FFFF_FFFF_FFFFL, 0xF000_0000_0000_0000L},
        };
        for (Object[] test : cases) {
            double value = (double) test[0];
            Float128 quad = Float128.of(value);
            assertEquals(test[1], quad.high(), "" + value);
            assertEquals(test[2], quad.low(), "" + value);
            assertEquals(
                    Double.doubleToLongBits(value) & Long.MAX_VALUE,
                    Double.doubleToLongBits(Math.abs(quad.toDouble())),
                    "" + value);
        }

        // the nearest `double` to an `f128`, with ties to even
        long tie = 1L << 59;
        assertEquals(1.0, Float128.ofBits(QUAD_ONE, tie).toDouble());
        assertEquals(1.0 + Math.ulp(1.0), Float128.ofBits(QUAD_ONE, tie | 1).toDouble());
        assertEquals(1.0 + 2 * Math.ulp(1.0), Float128.ofBits(QUAD_ONE, tie | 1L << 60).toDouble());
        assertEquals(Double.POSITIVE_INFINITY, QUAD_MAX.toDouble());
        assertEquals(0.0, Float128.ofBits(0, 1).toDouble());
        assertEquals(0.0, Float128.ofBits((long) (16383 - 1075) << 48, 0).toDouble());
        assertEquals(Double.MIN_VALUE, Float128.ofBits((long) (16383 - 1075) << 48, 1).toDouble());
        assertEquals(
                Double.POSITIVE_INFINITY,
                Float128.ofBits(0x43FE_FFFF_FFFF_FFFFL, 0xF800_0000_0000_0000L).toDouble());
    }

    @Test
    void quadText() {
        // the text of an `f128` is its shortest decimal, laid out like a `double` in JSON
        Map<String, Float128> texts =
                Map.of(
                        "0.0",
                        Float128.ZERO,
                        "1.0",
                        Float128.ofBits(QUAD_ONE, 0),
                        "-1.0",
                        Float128.ofBits(QUAD_ONE | Long.MIN_VALUE, 0),
                        "0.1",
                        Float128.ofBits(0x3FFB_9999_9999_9999L, 0x9999_9999_9999_999AL),
                        "0.5",
                        Float128.ofBits(0x3FFE_0000_0000_0000L, 0),
                        "NaN",
                        Float128.NAN,
                        "Infinity",
                        Float128.INFINITY,
                        "-Infinity",
                        Float128.NEG_INFINITY);
        for (Map.Entry<String, Float128> text : texts.entrySet()) {
            assertEquals(text.getKey(), text.getValue().toString());
            assertEquals(text.getValue(), Float128.parse(text.getKey()));
        }
        String[][] cases = {
            {"1e15", "1000000000000000.0"},
            {"1e16", "1e+16"},
            {"12345.678", "12345.678"},
            {"0.00001", "0.00001"},
            {"0.000001", "1e-6"},
            {"-1.5e-300", "-1.5e-300"},
            {
                "1.189731495357231765085759326628007e4932",
                "1.189731495357231765085759326628007e+4932"
            },
            {"6.475175119438025110924438958227647e-4966", "6e-4966"},
            {"1e5000", "Infinity"},
            {"-1e5000", "-Infinity"},
            {"1e-5000", "0.0"},
            {"-0", "0.0"},
            {"0012.50", "12.5"},
            {"3.3e-4966", "6e-4966"},
            {"3.2e-4966", "0.0"},
        };
        for (String[] test : cases) {
            assertEquals(test[1], Float128.parse(test[0]).toString(), test[0]);
        }
        assertEquals(QUAD_MAX, Float128.parse("1.189731495357231765085759326628007e4932"));
        assertEquals(Float128.ofBits(0, 1), Float128.parse("6e-4966"));

        // the `f128` of each `double` is read back from its text
        for (double value :
                new double[] {
                    0.1, 1.0 / 3, 2.0 / 3, 1e-310, 123456789.0, Double.MAX_VALUE, Double.MIN_NORMAL
                }) {
            Float128 quad = Float128.of(value);
            assertEquals(quad, Float128.parse(quad.toString()), "" + value);
        }

        // text that isn't a number is rejected
        for (String text :
                List.of("", "-", "1.", ".5", "1e", "1e+", "+1", " 1", "1 ", "0x1", "inf", "1,5")) {
            assertThrows(NumberFormatException.class, () -> Float128.parse(text), text);
        }

        // >1000 significant digits, large zero-runs canceling exponents, and asymmetric powers of 2
        assertEquals(Float128.of(1.0), Float128.parse("0." + "0".repeat(1_000_000) + "1e+1000001"));
        assertEquals(Float128.of(1.0), Float128.parse("1" + "0".repeat(1_000_001) + "e-1000001"));
        assertEquals(Float128.of(1.0), Float128.parse("1." + "0".repeat(1_500) + "5"));
        assertTrue(Float128.parse("1".repeat(1001)).isFinite());
        Float128 powerOfTwo = Float128.ofBits((long) (16383 - 113) << 48, 0);
        assertEquals(powerOfTwo, Float128.parse(powerOfTwo.toString()));
    }

    @Test
    void hardeningEdges() throws Exception {
        // Fixeds rejects huge BigDecimal exponents without OOM and trims leading zeros
        assertThrows(
                IllegalArgumentException.class,
                () -> Fixeds.check(new BigDecimal("1e100000000"), 10, 2));
        assertThrows(
                IllegalArgumentException.class,
                () -> Fixeds.check(new BigDecimal("1e-100000000"), 10, 2));
        assertEquals(new BigDecimal("12.50"), Fixeds.parse("0".repeat(10_000) + "12.50", 10, 2));
        assertEquals(null, Fixeds.parse("1" + "0".repeat(10_000), 10, 2));

        // quoted 64-bit and 128-bit JSON integers reject leading '+' and handle long leading zeros
        assertThrows(JsonException.class, () -> fromJson(Scalars.U64, "\"+1\""));
        assertThrows(JsonException.class, () -> fromJson(Scalars.I64, "\"+1\""));
        assertThrows(JsonException.class, () -> fromJson(Scalars.U128, "\"+1\""));
        assertThrows(JsonException.class, () -> fromJson(Scalars.I128, "\"+1\""));
        assertEquals(42L, fromJson(Scalars.U64, "\"" + "0".repeat(10_000) + "42\""));
        assertEquals(
                BigInteger.valueOf(7),
                fromJson(Scalars.BIG_INT, "\"" + "0".repeat(10_000) + "7\""));

        // JsonReader and Json.keyChar reject raw lone surrogates
        assertThrows(JsonException.class, () -> new JsonReader("\"\uD800\"").nextString());
        assertThrows(JsonException.class, () -> new JsonReader("\"a\\n\uD800\"").nextString());
        assertThrows(JsonException.class, () -> Json.keyChar(new JsonReader(""), "\uD800"));

        // Bitset.ofBytes enforces MAX_BITS
        assertThrows(
                IllegalArgumentException.class,
                () -> Bitset.ofBytes(new byte[0], Bitset.MAX_BITS + 1));

        // oversized fixed-length JSON arrays and [u8; N] reject before decoding all elements
        Codec<List<String>> twoStrings = Containers.array(Scalars.STRING, 2);
        assertThrows(JsonException.class, () -> fromJson(twoStrings, "[\"a\",\"b\",123]"));
        assertThrows(
                JsonException.class,
                () -> fromJson(Lists.u8List(2), "\"" + "A".repeat(1000) + "\""));

        // zero-length variable-size array rejects trailing bytes
        Codec<List<String>> emptyStrings = Containers.array(Scalars.STRING, 0);
        assertEquals("", encode(emptyStrings, List.of()));
        assertEquals(List.of(), decode(emptyStrings, ""));
        DecodeException trailing =
                assertThrows(DecodeException.class, () -> decode(emptyStrings, "01"));
        assertEquals(DecodeException.Reason.TOO_LONG, trailing.reason());
    }

    @Test
    void quadValidationAndOrder() throws Exception {
        // `-0.0` and any NaN but the one NaN aren't values
        assertTrue(Float128.isValidBits(0, 0));
        assertFalse(Float128.isValidBits(Long.MIN_VALUE, 0));
        assertTrue(Float128.isValidBits(Float128.NAN_HIGH, 0));
        assertFalse(Float128.isValidBits(Float128.NAN_HIGH, 1));
        assertFalse(Float128.isValidBits(Float128.NAN_HIGH | Long.MIN_VALUE, 0));
        assertFalse(Float128.isValidBits(0x7FFF_0000_0000_0000L, 1));
        DecodeException error =
                assertThrows(
                        DecodeException.class,
                        () -> decode(Scalars.F128, "00000000000000000000000000000080"));
        assertEquals(DecodeException.Reason.INVALID_FLOAT, error.reason());
        assertEquals("0000000000000000000000000000ff3f", encode(Scalars.F128, Float128.of(1.0)));

        // an `f128` is ordered by number, with the NaN last
        assertIncreasing(
                Scalars.F128,
                List.of(
                        Float128.NEG_INFINITY,
                        Float128.of(-1.0),
                        Float128.ZERO,
                        Float128.ofBits(0, 1),
                        Float128.INFINITY,
                        Float128.NAN));

        // an `f128` is never a number in JSON, which would lose its precision
        assertEquals("\"0.1\"", toJson(Scalars.F128, Float128.parse("0.1")));
        assertThrows(JsonException.class, () -> fromJson(Scalars.F128, "0.1"));
        assertThrows(JsonException.class, () -> fromJson(Scalars.F128, "\"0.1x\""));
        FloatMessage message =
                new FloatMessage()
                        .withOne(half(0x2E66))
                        .withTwo(Float128.parse("0.1"))
                        .withThree(List.of(Float128.NAN, Float128.NEG_INFINITY, QUAD_MAX));
        assertEquals(
                "{\"one\":0.1,\"two\":\"0.1\",\"three\":[\"NaN\",\"-Infinity\","
                        + "\"1.189731495357231765085759326628007e+4932\"]}",
                message.toJson());
        assertEquals(message, FloatMessage.fromJson(message.toJson()));
    }

    //
    // fixed<P, S>
    //

    @Test
    void decimals() throws Exception {
        // the text has exactly `S` digits after the point
        Object[][] texts = {
            {0L, "0.00"},
            {1250L, "12.50"},
            {-5L, "-0.05"},
            {-100L, "-1.00"},
            {9_999_999_999L, "99999999.99"},
            {-9_999_999_999L, "-99999999.99"},
        };
        for (Object[] test : texts) {
            BigDecimal value = BigDecimal.valueOf((long) test[0], 2);
            assertEquals(test[1], Fixeds.text(value, 10, 2));
            assertEquals(value, Fixeds.parse((String) test[1], 10, 2));
        }
        assertEquals("-12", Fixeds.text(BigDecimal.valueOf(-12), 5, 0));
        String nines = "9".repeat(38);
        assertEquals("-0." + nines, Fixeds.text(new BigDecimal("-0." + nines), 38, 38));
        assertEquals(nines, Fixeds.text(new BigDecimal(nines), 38, 0));

        // fewer digits after the point are read too, and no rounding is done
        Object[][] parses = {
            {"12", 1200L},
            {"12.5", 1250L},
            {"-0", 0L},
            {"-0.00", 0L},
            {"007.10", 710L},
            {"12.505", null},
            {"100000000", null},
            {"", null},
            {"-", null},
            {"12.", null},
            {".5", null},
            {"+1", null},
            {"1e2", null},
            {" 1", null},
            {"1-", null},
            {"1.2.3", null},
        };
        for (Object[] test : parses) {
            BigDecimal parsed = Fixeds.parse((String) test[0], 10, 2);
            Object scaled = parsed == null ? null : parsed.unscaledValue().longValueExact();
            assertEquals(test[1], scaled, (String) test[0]);
        }

        // a setter checks a decimal and gives it the scale of its type
        Prices prices = new Prices(new BigDecimal("9.9"), BigDecimal.ONE);
        assertEquals(new BigDecimal("9.90"), prices.low());
        assertEquals(new BigDecimal("1.00"), prices.high());
        assertThrows(IllegalArgumentException.class, () -> prices.setLow(new BigDecimal("0.001")));
        assertThrows(IllegalArgumentException.class, () -> prices.setLow(new BigDecimal("1e8")));
        assertThrows(
                EncodeException.class, () -> encode(Scalars.fixed(10, 2), new BigDecimal("0.001")));

        // Collections of decimals check and scale their elements and map entries when set.
        FixedFields fields =
                new FixedFields(
                        BigDecimal.ONE,
                        BigDecimal.ONE,
                        BigDecimal.ZERO,
                        BigDecimal.ONE,
                        List.of(new BigDecimal("1.5")),
                        List.of(new BigDecimal("2"), new BigDecimal("-3.25")),
                        Set.of(new BigDecimal("4.0")),
                        Map.of(new BigDecimal("5.5"), new BigDecimal("6.2")),
                        List.of(prices));
        assertEquals(List.of(new BigDecimal("1.50")), fields.six());
        assertEquals(
                List.of(new BigDecimal("2.0000000000"), new BigDecimal("-3.2500000000")),
                fields.seven());
        assertEquals(new BigDecimal("4"), fields.eight().first());
        assertEquals(new BigDecimal("5.50"), fields.nine().firstKey());
        assertEquals(new BigDecimal("6.20000"), fields.nine().get(new BigDecimal("5.50")));
        assertThrows(
                IllegalArgumentException.class,
                () -> fields.setSix(List.of(new BigDecimal("0.001"))));
        assertThrows(
                IllegalArgumentException.class, () -> fields.setSixAt(0, new BigDecimal("0.001")));
        assertThrows(
                IllegalArgumentException.class,
                () -> fields.setSeven(List.of(BigDecimal.ZERO, new BigDecimal("0.00000000001"))));
        assertThrows(
                IllegalArgumentException.class,
                () -> fields.setSevenAt(0, new BigDecimal("0.00000000001")));
        assertThrows(
                IllegalArgumentException.class,
                () -> fields.setEight(Set.of(new BigDecimal("1.5"))));
        assertThrows(
                IllegalArgumentException.class,
                () -> fields.addEightElement(new BigDecimal("100000")));
        assertThrows(
                IllegalArgumentException.class,
                () -> fields.setNine(Map.of(new BigDecimal("0.001"), BigDecimal.ONE)));
        assertThrows(
                IllegalArgumentException.class,
                () -> fields.setNine(Map.of(BigDecimal.ONE, new BigDecimal("0.000001"))));
        assertThrows(
                IllegalArgumentException.class,
                () -> fields.setNineEntry(new BigDecimal("0.001"), BigDecimal.ONE));
        assertThrows(
                IllegalArgumentException.class,
                () -> fields.setNineEntry(BigDecimal.ONE, new BigDecimal("0.000001")));
        fields.setSixAt(0, new BigDecimal("7"));
        assertEquals(List.of(new BigDecimal("7.00")), fields.six());
        fields.setNineEntry(new BigDecimal("8"), new BigDecimal("9.1"));
        assertEquals(new BigDecimal("9.10000"), fields.nine().get(new BigDecimal("8.00")));

        FixedMessage fixedMessage = new FixedMessage().withThree(Map.of(new BigDecimal("2"), "a"));
        assertEquals(new BigDecimal("2.00"), fixedMessage.three().orElseThrow().firstKey());
        assertThrows(
                IllegalArgumentException.class,
                () -> fixedMessage.setThree(Map.of(new BigDecimal("0.001"), "bad")));
        assertThrows(
                IllegalArgumentException.class,
                () -> fixedMessage.setThreeEntry(new BigDecimal("0.001"), "bad"));

        // it is ordered by number, and equal by number in a collection
        assertIncreasing(
                Scalars.fixed(10, 2),
                List.of(
                        new BigDecimal("-1.00"),
                        new BigDecimal("-0.99"),
                        new BigDecimal("-0.01"),
                        BigDecimal.ZERO,
                        new BigDecimal("0.99"),
                        BigDecimal.ONE));
        assertTrue(Scalars.fixed(10, 2).equal(new BigDecimal("1.5"), new BigDecimal("1.50")));
        assertEquals(
                Scalars.fixed(10, 2).hash(new BigDecimal("1.5")),
                Scalars.fixed(10, 2).hash(new BigDecimal("1.50")));
    }

    @Test
    void decimalEncoding() throws Exception {
        // a decimal of at most 18 digits is an `i64`, and of more an `i128`
        assertEquals(
                "0100e204000000000000",
                HEX.formatHex(new FixedCase.Small(new BigDecimal("12.50")).encode()));
        assertEquals(
                "0200001cf4abfdffffffffffffffffffffff",
                HEX.formatHex(new FixedCase.Large(new BigDecimal("-1")).encode()));

        // a scaled integer of more than `P` digits is rejected
        for (long scaled : new long[] {10_000_000_000L, -10_000_000_000L, Long.MIN_VALUE}) {
            byte[] bytes = new Prices(BigDecimal.ONE, BigDecimal.ONE).encode();
            for (int index = 0; index < 8; index++) {
                bytes[8 + index] = (byte) (scaled >>> (8 * index));
            }
            DecodeException error = assertThrows(DecodeException.class, () -> Prices.decode(bytes));
            assertEquals(DecodeException.Reason.INVALID_FIXED, error.reason(), "" + scaled);
        }
    }

    @Test
    void decimalJson() throws Exception {
        // a decimal is its text, and it is a text key
        FixedMessage message =
                new FixedMessage()
                        .withOne(new BigDecimal("-0.5"))
                        .withTwo(new BigDecimal("9".repeat(38)))
                        .withThree(Map.of(new BigDecimal("2"), "two"));
        assertEquals(
                "{\"one\":\"-0.50\",\"two\":\""
                        + "9".repeat(38)
                        + "\",\"three\":{\"2.00\":\"two\"}}",
                message.toJson());
        assertEquals(message, FixedMessage.fromJson(message.toJson()));

        // shorter text and an integer are read, and a float number or more digits aren't
        Codec<BigDecimal> price = Scalars.fixed(10, 2);
        assertEquals(new BigDecimal("7.50"), fromJson(price, "\"7.5\""));
        assertEquals(new BigDecimal("-7.00"), fromJson(price, "-7"));
        for (String json : List.of("\"7.555\"", "7.5", "\"1000000000\"", "10000000000", "\"x\"")) {
            assertThrows(JsonException.class, () -> fromJson(price, json), json);
        }
    }

    //
    // Probabilities
    //

    @Test
    void probabilities() {
        // a probability is `n / MAX`, so 0 and 1 are exact
        assertEquals(0.0, Probability8.ZERO.toDouble());
        assertEquals(1.0, Probability8.ONE.toDouble());
        assertEquals(-1, Probability32.ONE.bits());
        assertEquals(0.2, new Probability8((byte) 51).toDouble());
        assertEquals(32768.0 / 65535.0, new Probability16((short) 32768).toDouble());

        // the nearest probability, clamped to 0 and 1
        double[] values = {
            0.0,
            1.0,
            0.5,
            0.2,
            0.001,
            0.002,
            -0.5,
            1.5,
            Double.NaN,
            Double.POSITIVE_INFINITY,
            Double.NEGATIVE_INFINITY
        };
        int[] bits = {0, 255, 128, 51, 0, 1, 0, 255, 0, 255, 0};
        for (int index = 0; index < values.length; index++) {
            assertEquals(
                    (byte) bits[index], Probability8.of(values[index]).bits(), "" + values[index]);
        }

        // every probability is read back from its `double`
        for (int bit = 0; bit <= 0xFFFF; bit++) {
            Probability16 value = new Probability16((short) bit);
            assertEquals(value, Probability16.of(value.toDouble()), "" + bit);
        }
        for (int bit : new int[] {0, 1, 2, 0x7FFF_FFFF, 0x8000_0000, 0xFFFF_FFFE, 0xFFFF_FFFF}) {
            Probability32 value = new Probability32(bit);
            assertEquals(value, Probability32.of(value.toDouble()), "" + bit);
        }

        // it is ordered by its bits
        assertIncreasing(
                Scalars.P8,
                List.of(
                        Probability8.ZERO,
                        new Probability8((byte) 1),
                        new Probability8((byte) 0x80),
                        Probability8.ONE));
    }

    @Test
    void probabilityJson() throws Exception {
        // a probability is its number, which is read back as the same probability
        ProbabilityMessage message =
                new ProbabilityMessage()
                        .withOne(new Probability8((byte) 51))
                        .withTwo(Probability32.ONE);
        assertEquals("{\"one\":0.2,\"two\":1.0}", message.toJson());
        assertEquals(
                "0.3333333333333333",
                toJson(Scalars.P32, new Probability32((int) (0xFFFF_FFFFL / 3))));

        // a number from 0 to 1 is read as the nearest probability
        assertEquals(Probability8.ONE, fromJson(Scalars.P8, "1"));
        assertEquals(new Probability8((byte) 128), fromJson(Scalars.P8, "0.5"));
        for (String json : List.of("-0.1", "1.01", "2", "-1", "\"0.5\"")) {
            assertThrows(JsonException.class, () -> fromJson(Scalars.P8, json), json);
        }
    }

    //
    // bigint
    //

    @Test
    void bigIntEncoding() throws Exception {
        // a `bigint` is its fewest little-endian two's complement bytes, and 0 has none
        Object[][] cases = {
            {"0", ""},
            {"1", "01"},
            {"-1", "ff"},
            {"127", "7f"},
            {"128", "8000"},
            {"-128", "80"},
            {"-129", "7fff"},
            {"255", "ff00"},
            {"256", "0001"},
            {"-256", "00ff"},
            {"-9223372036854775808", "0000000000000080"},
            {"18446744073709551615", "ffffffffffffffff00"},
        };
        for (Object[] test : cases) {
            BigInteger value = new BigInteger((String) test[0]);
            assertEquals(test[1], encode(Scalars.BIG_INT, value), value.toString());
            assertEquals(value, decode(Scalars.BIG_INT, (String) test[1]), value.toString());
        }

        // more bytes than the fewest are rejected
        for (String hex : List.of("00", "7f00", "ffff", "80ff", "010000", "0000")) {
            DecodeException error =
                    assertThrows(DecodeException.class, () -> decode(Scalars.BIG_INT, hex));
            assertEquals(DecodeException.Reason.INVALID_BIG_INT, error.reason(), hex);
        }

        // it is ordered by number
        assertIncreasing(
                Scalars.BIG_INT,
                List.of(
                                "-1000000000000000000000000000000",
                                "-129",
                                "-128",
                                "-1",
                                "0",
                                "1",
                                "127",
                                "128",
                                "255",
                                "256",
                                "1000000000000000000000000000000")
                        .stream()
                        .map(BigInteger::new)
                        .toList());
    }

    @Test
    void bigIntJson() throws Exception {
        // a `bigint` is its decimal text, and it is a text key
        BigIntMessage message =
                new BigIntMessage()
                        .withOne(BigInteger.valueOf(-129))
                        .withTwo(
                                List.of(
                                        BigInteger.ZERO,
                                        BigInteger.TWO.pow(128).subtract(BigInteger.ONE)))
                        .withThree(Map.of(BigInteger.valueOf(7), "seven"));
        assertEquals(
                "{\"one\":\"-129\",\"two\":[\"0\",\"340282366920938463463374607431768211455\"],"
                        + "\"three\":{\"7\":\"seven\"}}",
                message.toJson());
        assertEquals(message, BigIntMessage.fromJson(message.toJson()));

        // the text, and an integer number
        assertEquals(BigInteger.valueOf(-5), fromJson(Scalars.BIG_INT, "-5"));
        assertEquals(BigInteger.ZERO, fromJson(Scalars.BIG_INT, "\"-0\""));
        assertEquals(BigInteger.valueOf(7), fromJson(Scalars.BIG_INT, "\"007\""));
        for (String json : List.of("\"1.5\"", "\"\"", "1.5", "\"+1\"", "\"-\"", "\"1e3\"")) {
            assertThrows(JsonException.class, () -> fromJson(Scalars.BIG_INT, json), json);
        }
    }
}
