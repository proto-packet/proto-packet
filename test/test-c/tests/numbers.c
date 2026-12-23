#include "tests.h"

#include <float.h>
#include <math.h>
#include <stdlib.h>

/** Creates the `f16` of the `bits`. */
static pp_f16 numbers_half(uint16_t bits) {
    pp_f16 value = {bits};
    return value;
}

/** Creates the `f128` of the `high` and `low` bits. */
static pp_f128 numbers_quad(uint64_t high, uint64_t low) {
    pp_f128 value = {{low, high}};
    return value;
}

/** The high bits of the `f128` 1. */
#define NUMBERS_QUAD_ONE 0x3FFF000000000000U

/** The high bits of the largest `f128`, whose low bits are all 1. */
#define NUMBERS_QUAD_MAX 0x7FFEFFFFFFFFFFFFU

/** The `f128` values at the edges: NaN, the infinities, the largest, a subnormal and 0. */
static const pp_f128 numbers_quad_edges[] = {
    {{0, 0x7FFF800000000000U}},
    {{0, 0x7FFF000000000000U}},
    {{0, 0xFFFF000000000000U}},
    {{UINT64_MAX, NUMBERS_QUAD_MAX}},
    {{1, 0}},
    {{UINT64_MAX, 0x0000FFFFFFFFFFFFU}},
    {{0, 0}},
    {{0, NUMBERS_QUAD_ONE | 0x8000000000000000U}},
};

/** Checks if the `f128` values `a` and `b` have the same bits. */
static bool numbers_is_same_quad(pp_f128 a, pp_f128 b) {
    return a.bits.low == b.bits.low && a.bits.high == b.bits.high;
}

/** Checks that the `count` values of the `type` in the `values` are in increasing order. */
static void numbers_check_order(const pp_type *type, const void *values, size_t count) {
    const uint8_t *bytes = values;
    for (size_t i = 1; i < count; i++) {
        int order = 0;
        CHECK_OK(
            pp_compare(type, bytes + ((i - 1) * type->size), bytes + (i * type->size), &order)
        );
        if (!CHECK(order < 0)) {
            (void)fprintf(stderr, "  %s: %zu\n", type->name, i);
        }
    }
}

/** Checks that the text of the `f128` `value` is the `expected` text. */
static void numbers_check_quad_text(pp_f128 value, const char *expected) {
    char text[PP_NUMBER_TEXT_SIZE];
    size_t len = pp_f128_to_text(value, text);
    if (!CHECK(len == strlen(expected) && memcmp(text, expected, len) == 0)) {
        (void)fprintf(stderr, "  expected: %s\n  written:  %.*s\n", expected, (int)len, text);
    }
}

/** Parses the `text` of an `f128`, which is checked to be valid. */
static pp_f128 numbers_quad_text(const char *text) {
    pp_f128 value = {{0, 0}};
    if (!CHECK_OK(pp_f128_from_text(text, strlen(text), &value))) {
        (void)fprintf(stderr, "  text: %s\n", text);
    }
    return value;
}

/** An `f16` is the nearest to an `f64`, and is exact as one. */
static void test_half_conversions(void) {
    static const struct {
        double value;
        uint16_t bits;
    } cases[] = {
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
        {3.0 * 0x1p-25, 0x0002},
        {0x1p-14, 0x0400},
        {0x1p-14 - 0x1p-24, 0x03FF},
        {1.0 + 0x1p-11, 0x3C00},
        {1.0 + (3.0 * 0x1p-11), 0x3C02},
        {-0.0, 0x0000},
        {(double)NAN, 0x7E00},
        {(double)INFINITY, 0x7C00},
        {-(double)INFINITY, 0xFC00},
        {1e-300, 0x0000},
    };

    for (size_t i = 0; i < sizeof cases / sizeof cases[0]; i++) {
        if (!CHECK(pp_f16_from_f64(cases[i].value).bits == cases[i].bits)) {
            (void)fprintf(stderr, "  value: %g\n", cases[i].value);
        }
    }

    // every `f16` is read back from its `f64` and its shortest `f64`
    for (uint32_t bits = 0; bits <= UINT16_MAX; bits++) {
        pp_f16 value = numbers_half((uint16_t)bits);
        if (pp_f16_is_valid_bits(value.bits)) {
            bool is_same = pp_f16_from_f64(pp_f16_to_f64(value)).bits == value.bits &&
                pp_f16_from_f64(pp_f16_to_shortest_f64(value)).bits == value.bits;
            if (!CHECK(is_same)) {
                (void)fprintf(stderr, "  bits: 0x%04X\n", (unsigned)bits);
            }
        }
    }
    CHECK(pp_f16_to_shortest_f64(numbers_half(0x2E66)) == 0.1);
    CHECK(pp_f16_to_shortest_f64(numbers_half(0x7BFF)) == 65500.0);
    CHECK(pp_f16_to_shortest_f64(numbers_half(0x3C01)) == 1.001);
    CHECK(pp_f16_to_shortest_f64(numbers_half(0x0001)) == 6e-8);
    CHECK(pp_f16_to_shortest_f64(numbers_half(0x2400)) == 0.01563);
    CHECK(pp_f16_to_shortest_f64(numbers_half(0x1400)) == 0.000977);
}

/** An `f16` is valid without `-0.0` and other NaNs, and is ordered by number with NaN last. */
static void test_half_validation_and_order(void) {
    static const struct {
        uint16_t bits;
        bool is_valid;
    } cases[] = {
        {0x0000, true},
        {0x8000, false},
        {0x7C00, true},
        {0x7E00, true},
        {0x7E01, false},
        {0x7C01, false},
        {0xFE00, false},
        {0x8001, true},
    };

    for (size_t i = 0; i < sizeof cases / sizeof cases[0]; i++) {
        CHECK(pp_f16_is_valid_bits(cases[i].bits) == cases[i].is_valid);
    }

    const pp_f16 ordered[] = {
        {0xFC00},
        {0xBC00},
        {0x8001},
        {0x0000},
        {0x0001},
        {0x7C00},
        {0x7E00},
    };
    numbers_check_order(&pp_f16_type, ordered, sizeof ordered / sizeof ordered[0]);

    // `-0.0` and a NaN with the wrong bits are rejected wherever they are
    static const char *const invalid[][2] = {
        {"003c0080", "0080"},
        {"003c017e", "017e"},
        {"003c00fe", "00fe"},
    };
    for (size_t i = 0; i < sizeof invalid / sizeof invalid[0]; i++) {
        support_check_decode_error(
            &test_numbers_floats_Halves_type,
            invalid[i][0],
            PP_ERROR_INVALID_FLOAT
        );
        support_check_decode_error(&test_List_f16_type, invalid[i][1], PP_ERROR_INVALID_FLOAT);
    }
}

/** An `f64` is exact as an `f128`, and an `f128` is the nearest `f64`. */
static void test_quad_conversions(void) {
    static const struct {
        double value;
        uint64_t high;
        uint64_t low;
    } exact[] = {
        {1.0, NUMBERS_QUAD_ONE, 0},
        {-1.0, NUMBERS_QUAD_ONE | 0x8000000000000000U, 0},
        {0.5, 0x3FFE000000000000U, 0},
        {-0.0, 0, 0},
        {(double)NAN, 0x7FFF800000000000U, 0},
        {(double)INFINITY, 0x7FFF000000000000U, 0},
        {0x1p-1074, 0x3BCD000000000000U, 0},
        {DBL_MAX, 0x43FEFFFFFFFFFFFFU, 0xF000000000000000U},
    };

    for (size_t i = 0; i < sizeof exact / sizeof exact[0]; i++) {
        pp_f128 value = pp_f128_from_f64(exact[i].value);
        CHECK(numbers_is_same_quad(value, numbers_quad(exact[i].high, exact[i].low)));
        double back = pp_f128_to_f64(value);
        CHECK(back == exact[i].value || (isnan(back) && isnan(exact[i].value)));
    }

    // the nearest `f64`, with ties to even
    static const struct {
        uint64_t high;
        uint64_t low;
        double value;
    } nearest[] = {
        {NUMBERS_QUAD_ONE, 0x0800000000000000U, 1.0},
        {NUMBERS_QUAD_ONE, 0x0800000000000001U, 1.0 + DBL_EPSILON},
        {NUMBERS_QUAD_ONE, 0x1800000000000000U, 1.0 + (2.0 * DBL_EPSILON)},
        {NUMBERS_QUAD_MAX, UINT64_MAX, (double)INFINITY},
        {0, 1, 0.0},
        {0x3BCC000000000000U, 0, 0.0},
        {0x3BCC000000000000U, 1, 0x1p-1074},
        {0x43FEFFFFFFFFFFFFU, 0xF800000000000000U, (double)INFINITY},
    };

    for (size_t i = 0; i < sizeof nearest / sizeof nearest[0]; i++) {
        pp_f128 value = numbers_quad(nearest[i].high, nearest[i].low);
        if (!CHECK(pp_f128_to_f64(value) == nearest[i].value)) {
            (void)fprintf(stderr, "  case: %zu\n", i);
        }
    }
}

/** The text of an `f128` is its shortest decimal, laid out like an `f64` in JSON. */
static void test_quad_text(void) {
    static const struct {
        uint64_t high;
        uint64_t low;
        const char *text;
    } exact[] = {
        {0, 0, "0.0"},
        {NUMBERS_QUAD_ONE, 0, "1.0"},
        {NUMBERS_QUAD_ONE | 0x8000000000000000U, 0, "-1.0"},
        {0x3FFB999999999999U, 0x999999999999999AU, "0.1"},
        {0x3FFE000000000000U, 0, "0.5"},
        {0x7FFF800000000000U, 0, "NaN"},
        {0x7FFF000000000000U, 0, "Infinity"},
        {0xFFFF000000000000U, 0, "-Infinity"},
    };

    for (size_t i = 0; i < sizeof exact / sizeof exact[0]; i++) {
        pp_f128 value = numbers_quad(exact[i].high, exact[i].low);
        numbers_check_quad_text(value, exact[i].text);
        CHECK(numbers_is_same_quad(numbers_quad_text(exact[i].text), value));
    }
    static const char *const nearest[][2] = {
        {"1e15", "1000000000000000.0"},
        {"1e16", "1e+16"},
        {"12345.678", "12345.678"},
        {"0.00001", "0.00001"},
        {"0.000001", "1e-6"},
        {"-1.5e-300", "-1.5e-300"},
        {"1.189731495357231765085759326628007e4932", "1.189731495357231765085759326628007e+4932"},
        {"6.475175119438025110924438958227647e-4966", "6e-4966"},
        {"1e5000", "Infinity"},
        {"-1e5000", "-Infinity"},
        {"1e-5000", "0.0"},
        {"-0", "0.0"},
        {"0012.50", "12.5"},
        {"3.3e-4966", "6e-4966"},
        {"3.2e-4966", "0.0"},
    };
    for (size_t i = 0; i < sizeof nearest / sizeof nearest[0]; i++) {
        numbers_check_quad_text(numbers_quad_text(nearest[i][0]), nearest[i][1]);
    }
    pp_f128 max = numbers_quad_text("1.189731495357231765085759326628007e4932");
    CHECK(numbers_is_same_quad(max, numbers_quad(NUMBERS_QUAD_MAX, UINT64_MAX)));
    CHECK(numbers_is_same_quad(numbers_quad_text("6e-4966"), numbers_quad(0, 1)));

    // every edge, and the `f128` of each `f64`, is read back from its text
    char text[PP_NUMBER_TEXT_SIZE];
    for (size_t i = 0; i < sizeof numbers_quad_edges / sizeof numbers_quad_edges[0]; i++) {
        pp_f128 value = numbers_quad_edges[i];
        size_t len = pp_f128_to_text(value, text);
        pp_f128 read = {{0, 0}};
        CHECK_OK(pp_f128_from_text(text, len, &read));
        CHECK(numbers_is_same_quad(read, value));
    }
    const double floats[] = {0.1, 1.0 / 3.0, 2.0 / 3.0, 1e-310, 123456789.0, DBL_MAX, DBL_MIN};
    for (size_t i = 0; i < sizeof floats / sizeof floats[0]; i++) {
        pp_f128 value = pp_f128_from_f64(floats[i]);
        size_t len = pp_f128_to_text(value, text);
        pp_f128 read = {{0, 0}};
        CHECK_OK(pp_f128_from_text(text, len, &read));
        CHECK(numbers_is_same_quad(read, value));
    }

    // long decimals with over 1000 significant digits and large zero runs round accurately
    {
        char *long_dec = support_alloc(12032);
        long_dec[0] = '1';
        long_dec[1] = '.';
        memset(long_dec + 2, '0', 11650);
        long_dec[11652] = '1';
        long_dec[11653] = '\0';
        pp_f128 one = numbers_quad_text("1.0");
        CHECK(numbers_is_same_quad(numbers_quad_text(long_dec), one));

        // zero-padded small fraction with large positive exponent equals 1.0
        long_dec[0] = '0';
        long_dec[1] = '.';
        memset(long_dec + 2, '0', 5000);
        memcpy(long_dec + 5002, "1e5001", 7);
        CHECK(numbers_is_same_quad(numbers_quad_text(long_dec), one));

        // integer with many trailing zeros and large negative exponent equals 1.0
        long_dec[0] = '1';
        memset(long_dec + 1, '0', 5000);
        memcpy(long_dec + 5001, "e-5000", 7);
        CHECK(numbers_is_same_quad(numbers_quad_text(long_dec), one));
        free(long_dec);
    }

    // asymmetric power of 2 uses exact shorter upper half-ULP
    {
        pp_f128 pow2 = {{0, (uint64_t)(16383 - 20) << 48}};
        char pow_text[PP_NUMBER_TEXT_SIZE];
        size_t pow_len = pp_f128_to_text(pow2, pow_text);
        pp_f128 read = {{0, 0}};
        CHECK_OK(pp_f128_from_text(pow_text, pow_len, &read));
        CHECK(numbers_is_same_quad(read, pow2));
    }

    // text that isn't a number is rejected
    static const char *const invalid[] = {
        "",
        "-",
        "1.",
        ".5",
        "1e",
        "1e+",
        "+1",
        " 1",
        "1 ",
        "0x1",
        "inf",
        "nan",
        "1,5",
    };
    for (size_t i = 0; i < sizeof invalid / sizeof invalid[0]; i++) {
        pp_f128 value = {{0, 0}};
        if (!CHECK_ERROR(
                pp_f128_from_text(invalid[i], strlen(invalid[i]), &value),
                PP_ERROR_INVALID_FLOAT
            )) {
            (void)fprintf(stderr, "  text: \"%s\"\n", invalid[i]);
        }
    }
}

/** An `f128` is valid without `-0.0` and other NaNs, and is ordered by number with NaN last. */
static void test_quad_validation_and_order(void) {
    static const struct {
        uint64_t high;
        uint64_t low;
        bool is_valid;
    } cases[] = {
        {0, 0, true},
        {0x8000000000000000U, 0, false},
        {0x7FFF800000000000U, 0, true},
        {0x7FFF800000000000U, 1, false},
        {0xFFFF800000000000U, 0, false},
        {0x7FFF000000000000U, 1, false},
    };

    for (size_t i = 0; i < sizeof cases / sizeof cases[0]; i++) {
        pp_u128 bits = {cases[i].low, cases[i].high};
        CHECK(pp_f128_is_valid_bits(bits) == cases[i].is_valid);
    }

    const pp_f128 ordered[] = {
        {{0, 0xFFFF000000000000U}},
        {{0, NUMBERS_QUAD_ONE | 0x8000000000000000U}},
        {{0, 0}},
        {{1, 0}},
        {{0, 0x7FFF000000000000U}},
        {{0, 0x7FFF800000000000U}},
    };
    numbers_check_order(&pp_f128_type, ordered, sizeof ordered / sizeof ordered[0]);

    // `-0.0` and a NaN with the wrong bits are rejected wherever they are
    const char *one = "0000000000000000000000000000ff3f";
    static const char *const invalid[] = {
        "00000000000000000000000000000080",
        "0100000000000000000000000080ff7f",
    };
    for (size_t i = 0; i < sizeof invalid / sizeof invalid[0]; i++) {
        char hex[2 * 32 + 1];
        (void)snprintf(hex, sizeof hex, "%s%s", one, invalid[i]);
        support_check_decode_error(&test_numbers_floats_Quads_type, hex, PP_ERROR_INVALID_FLOAT);
        support_check_decode_error(&pp_f128_type, invalid[i], PP_ERROR_INVALID_FLOAT);
    }
}

/** An `f16` is the number of its shortest decimal, and an `f128` is the text of it. */
static void test_float_json(void) {
    support_check_json(&pp_f16_type, "0.1", "0.1");
    support_check_json(&pp_f16_type, "65504", "65500.0");
    support_check_json(&pp_f16_type, "6e-8", "6e-8");
    support_check_json(&pp_f16_type, "\"NaN\"", "\"NaN\"");
    support_check_json(&pp_f16_type, "\"-Infinity\"", "\"-Infinity\"");
    support_check_json(&pp_f16_type, "0.1000001", "0.1");
    support_check_json(&pp_f16_type, "65519", "65500.0");
    support_check_json_error(&pp_f16_type, "65520", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_f16_type, "1e300", PP_ERROR_JSON_VALUE);

    // an `f128` is never a number, which would lose its precision
    support_check_json(&pp_f128_type, "\"0.1\"", "\"0.1\"");
    support_check_json(&pp_f128_type, "\"-1e5000\"", "\"-Infinity\"");
    support_check_json_error(&pp_f128_type, "0.1", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_f128_type, "\"0.1x\"", PP_ERROR_JSON_VALUE);
}

/** Parses the `text` of a `fixed<10, 2>`, which is checked to be valid. */
static pp_fixed64 numbers_price(const char *text) {
    pp_fixed64 value = {0};
    if (!CHECK_OK(pp_fixed_from_text(&test_Fixed10_2_type, text, strlen(text), &value))) {
        (void)fprintf(stderr, "  text: %s\n", text);
    }
    return value;
}

/** Checks that the text of the `fixed<P, S>` of the `type` at the `value` is the `expected` text. */
static void numbers_check_fixed_text(const pp_type *type, const void *value, const char *expected) {
    char text[PP_NUMBER_TEXT_SIZE];
    size_t len = pp_fixed_to_text(type, value, text);
    if (!CHECK(len == strlen(expected) && memcmp(text, expected, len) == 0)) {
        (void)fprintf(stderr, "  expected: %s\n  written:  %.*s\n", expected, (int)len, text);
    }
}

/** A decimal is a scaled integer of at most `P` digits, ordered by number. */
static void test_fixed_decimals(void) {
    const pp_type *price = &test_Fixed10_2_type;

    static const struct {
        int64_t scaled;
        bool is_valid;
    } cases[] = {
        {1250, true},
        {9999999999, true},
        {-9999999999, true},
        {10000000000, false},
        {-10000000000, false},
        {INT64_MIN, false},
    };

    for (size_t i = 0; i < sizeof cases / sizeof cases[0]; i++) {
        pp_fixed64 value = {cases[i].scaled};
        CHECK(pp_fixed_is_valid(price, &value) == cases[i].is_valid);
    }
    const pp_fixed128 large_invalid[] = {
        {{0x098A224000000000U, 0x4B3B4CA85A86C47AU}},
        {{0xF675DDC000000000U, -0x4B3B4CA85A86C47B}},
        {{UINT64_MAX, INT64_MAX}},
    };
    for (size_t i = 0; i < sizeof large_invalid / sizeof large_invalid[0]; i++) {
        CHECK(!pp_fixed_is_valid(&test_Fixed38_10_type, &large_invalid[i]));
    }
    pp_fixed128 large_max = {{0x098A223FFFFFFFFFU, 0x4B3B4CA85A86C47AU}};
    CHECK(pp_fixed_is_valid(&test_Fixed38_10_type, &large_max));
    pp_fixed64 twelve = numbers_price("12.5");
    CHECK(pp_fixed_to_f64(price, &twelve) == 12.5);

    const pp_fixed64 ordered[] = {
        numbers_price("-1.00"),
        numbers_price("-0.99"),
        numbers_price("-0.01"),
        numbers_price("0"),
        numbers_price("0.99"),
        numbers_price("1"),
    };
    numbers_check_order(price, ordered, sizeof ordered / sizeof ordered[0]);

    // a scaled integer of more than `P` digits is rejected wherever it is
    static const char *const invalid[] = {
        "640000000000000000e40b5402000000",
        "6400000000000000001cf4abfdffffff",
        "64000000000000000000000000000080",
    };
    for (size_t i = 0; i < sizeof invalid / sizeof invalid[0]; i++) {
        support_check_decode_error(
            &test_numbers_fixed_Prices_type,
            invalid[i],
            PP_ERROR_INVALID_FIXED
        );
        support_check_decode_error(price, invalid[i] + 16, PP_ERROR_INVALID_FIXED);
    }
}

/** The text of a decimal has exactly `S` digits after the point, and is read without rounding. */
static void test_fixed_text(void) {
    const pp_type *price = &test_Fixed10_2_type;

    static const struct {
        int64_t scaled;
        const char *text;
    } exact[] = {
        {0, "0.00"},
        {1250, "12.50"},
        {-5, "-0.05"},
        {-100, "-1.00"},
        {9999999999, "99999999.99"},
        {-9999999999, "-99999999.99"},
    };

    for (size_t i = 0; i < sizeof exact / sizeof exact[0]; i++) {
        pp_fixed64 value = {exact[i].scaled};
        numbers_check_fixed_text(price, &value, exact[i].text);
        CHECK(numbers_price(exact[i].text).scaled == exact[i].scaled);
    }
    pp_fixed64 whole = {-12};
    numbers_check_fixed_text(&test_Fixed5_0_type, &whole, "-12");
    const char *nines = "99999999999999999999999999999999999999";
    const char *fraction = "-0.99999999999999999999999999999999999999";
    pp_fixed128 large = {{0, 0}};
    CHECK_OK(pp_fixed_from_text(&test_Fixed38_0_type, nines, strlen(nines), &large));
    numbers_check_fixed_text(&test_Fixed38_0_type, &large, nines);
    CHECK_OK(pp_fixed_from_text(&test_Fixed38_38_type, fraction, strlen(fraction), &large));
    numbers_check_fixed_text(&test_Fixed38_38_type, &large, fraction);

    // fewer digits after the point are read too, and no rounding is done
    static const struct {
        const char *text;
        int64_t scaled;
    } shorter[] = {
        {"12", 1200},
        {"12.5", 1250},
        {"-0", 0},
        {"-0.00", 0},
        {"007.10", 710},
    };

    for (size_t i = 0; i < sizeof shorter / sizeof shorter[0]; i++) {
        CHECK(numbers_price(shorter[i].text).scaled == shorter[i].scaled);
    }
    static const char *const invalid[] = {
        "12.505",
        "100000000",
        "",
        "-",
        "12.",
        ".5",
        "+1",
        "1e2",
        " 1",
        "1-",
        "1.2.3",
    };
    for (size_t i = 0; i < sizeof invalid / sizeof invalid[0]; i++) {
        pp_fixed64 value = {0};
        pp_error error = pp_fixed_from_text(price, invalid[i], strlen(invalid[i]), &value);
        if (!CHECK_ERROR(error, PP_ERROR_INVALID_FIXED)) {
            (void)fprintf(stderr, "  text: \"%s\"\n", invalid[i]);
        }
    }
    pp_fixed64 value = {0};
    CHECK_ERROR(pp_fixed_from_text(&test_Fixed5_0_type, "1.5", 3, &value), PP_ERROR_INVALID_FIXED);
}

/** A decimal is its text, and is read from shorter text and integer numbers. */
static void test_fixed_json(void) {
    const pp_type *price = &test_Fixed10_2_type;
    support_check_json(price, "\"-0.5\"", "\"-0.50\"");
    support_check_json(price, "\"7.5\"", "\"7.50\"");
    support_check_json(price, "-7", "\"-7.00\"");
    support_check_json(&test_Fixed38_0_type, "\"-0\"", "\"0\"");
    support_check_json_error(price, "\"7.555\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(price, "7.5", PP_ERROR_JSON_VALUE);
    support_check_json_error(price, "\"1000000000\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(price, "10000000000", PP_ERROR_JSON_VALUE);
    support_check_json_error(price, "\"x\"", PP_ERROR_JSON_VALUE);
}

/** A probability is `n / MAX`, the nearest to an `f64` and clamped to 0 and 1. */
static void test_probabilities(void) {
    pp_p8 zero = {0};
    pp_p8 one = {UINT8_MAX};
    pp_p8 fifth = {51};
    pp_p16 half = {32768};
    CHECK(pp_p8_to_f64(zero) == 0.0);
    CHECK(pp_p8_to_f64(one) == 1.0);
    CHECK(pp_p8_to_f64(fifth) == 0.2);
    CHECK(pp_p16_to_f64(half) == 32768.0 / 65535.0);

    static const struct {
        double value;
        uint8_t bits;
    } cases[] = {
        {0.0, 0},
        {1.0, 255},
        {0.5, 128},
        {0.2, 51},
        {0.001, 0},
        {0.002, 1},
        {-0.5, 0},
        {1.5, 255},
        {(double)NAN, 0},
        {(double)INFINITY, 255},
        {-(double)INFINITY, 0},
    };

    for (size_t i = 0; i < sizeof cases / sizeof cases[0]; i++) {
        if (!CHECK(pp_p8_from_f64(cases[i].value).bits == cases[i].bits)) {
            (void)fprintf(stderr, "  value: %g\n", cases[i].value);
        }
    }
    CHECK(pp_p32_from_f64(1.0).bits == UINT32_MAX);

    // every probability is read back from its `f64`
    for (uint32_t bits = 0; bits <= UINT16_MAX; bits++) {
        pp_p16 value = {(uint16_t)bits};
        CHECK(pp_p16_from_f64(pp_p16_to_f64(value)).bits == value.bits);
    }
    const uint32_t wide[] = {
        0,
        1,
        2,
        UINT32_MAX / 2,
        (UINT32_MAX / 2) + 1,
        UINT32_MAX - 1,
        UINT32_MAX,
    };
    for (size_t i = 0; i < sizeof wide / sizeof wide[0]; i++) {
        pp_p32 value = {wide[i]};
        CHECK(pp_p32_from_f64(pp_p32_to_f64(value)).bits == value.bits);
    }

    // it is ordered by its bits
    const pp_p8 ordered[] = {{1}, {2}};
    numbers_check_order(&pp_p8_type, ordered, 2);
}

/** A probability is its number, and a number from 0 to 1 is read as the nearest one. */
static void test_probability_json(void) {
    support_check_json(&pp_p8_type, "0.2", "0.2");
    support_check_json(&pp_p8_type, "1", "1.0");
    support_check_json(&pp_p8_type, "0.5", "0.5019607843137255");
    support_check_json(&pp_p8_type, "0", "0.0");
    support_check_json(&pp_p32_type, "0.3333333333333333", "0.3333333333333333");
    support_check_json_error(&pp_p8_type, "-0.1", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_p8_type, "1.01", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_p8_type, "2", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_p8_type, "-1", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_p8_type, "\"0.5\"", PP_ERROR_JSON_VALUE);
}

/** Checks that the `bigint` `value` encodes and decodes as the `len` `bytes`. */
static void numbers_check_bigint_bytes(pp_bigint value, const uint8_t *bytes, size_t len) {
    pp_arena arena;
    pp_arena_init(&arena);
    pp_bytes encoded = {NULL, 0};
    if (CHECK_OK(pp_encode_arena(&pp_bigint_type, &value, &arena, &encoded))) {
        CHECK(encoded.len == len && (len == 0 || memcmp(encoded.data, bytes, len) == 0));
    }
    pp_bigint decoded = {NULL, 0};
    if (CHECK_OK(pp_decode(&pp_bigint_type, bytes, len, &arena, &decoded))) {
        CHECK(decoded.len == len && (len == 0 || memcmp(decoded.data, bytes, len) == 0));
    }
    pp_arena_free(&arena);
}

/** Checks that the text of the `bigint` `value` is the `expected` text. */
static void numbers_check_bigint_text(pp_bigint value, const char *expected) {
    pp_arena arena;
    pp_arena_init(&arena);
    pp_string text = {NULL, 0};
    if (CHECK_OK(pp_bigint_to_text(value, &arena, &text))) {
        if (!CHECK(text.len == strlen(expected) && memcmp(text.data, expected, text.len) == 0)) {
            (void)fprintf(
                stderr,
                "  expected: %s\n  written:  %.*s\n",
                expected,
                (int)text.len,
                text.data
            );
        }
    }
    pp_arena_free(&arena);
}

/** A `bigint` is its fewest little-endian two's complement bytes, and 0 has none. */
static void test_big_int_encoding(void) {
    static const struct {
        int64_t value;
        uint8_t bytes[8];
        size_t len;
    } cases[] = {
        {0, {0}, 0},
        {1, {0x01}, 1},
        {-1, {0xFF}, 1},
        {127, {0x7F}, 1},
        {128, {0x80, 0x00}, 2},
        {-128, {0x80}, 1},
        {-129, {0x7F, 0xFF}, 2},
        {255, {0xFF, 0x00}, 2},
        {256, {0x00, 0x01}, 2},
        {-256, {0x00, 0xFF}, 2},
        {INT64_MIN, {0, 0, 0, 0, 0, 0, 0, 0x80}, 8},
    };

    uint8_t bytes[PP_BIGINT_INT_SIZE];
    for (size_t i = 0; i < sizeof cases / sizeof cases[0]; i++) {
        pp_bigint value = pp_bigint_from_i64(cases[i].value, bytes);
        numbers_check_bigint_bytes(value, cases[i].bytes, cases[i].len);
        int64_t back = 0;
        pp_bigint from_bytes = pp_bigint_from_signed_bytes(cases[i].bytes, cases[i].len);
        CHECK(pp_bigint_to_i64(from_bytes, &back) && back == cases[i].value);
    }
    const uint8_t u64_max[] = {0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00};
    numbers_check_bigint_bytes(pp_bigint_from_u64(UINT64_MAX, bytes), u64_max, sizeof u64_max);

    // more bytes than the fewest are rejected
    static const struct {
        uint8_t bytes[3];
        size_t len;
    } invalid[] = {
        {{0x00}, 1},
        {{0x7F, 0x00}, 2},
        {{0xFF, 0xFF}, 2},
        {{0x80, 0xFF}, 2},
        {{0x01, 0x00, 0x00}, 3},
        {{0x00, 0x00}, 2},
    };

    pp_arena arena;
    pp_arena_init(&arena);
    for (size_t i = 0; i < sizeof invalid / sizeof invalid[0]; i++) {
        pp_bigint value = {invalid[i].bytes, invalid[i].len};
        CHECK(!pp_bigint_is_valid(value));
        pp_bigint decoded = {NULL, 0};
        CHECK_ERROR(
            pp_decode(&pp_bigint_type, invalid[i].bytes, invalid[i].len, &arena, &decoded),
            PP_ERROR_INVALID_BIG_INT
        );
        pp_bytes encoded = {NULL, 0};
        CHECK_ERROR(
            pp_encode_arena(&pp_bigint_type, &value, &arena, &encoded),
            PP_ERROR_INVALID_BIG_INT
        );
    }
    pp_arena_free(&arena);
    const uint8_t padded[] = {0x7F, 0x00, 0x00};
    const uint8_t minus_one[] = {0xFF, 0xFF};
    int64_t back = 0;
    CHECK(pp_bigint_to_i64(pp_bigint_from_signed_bytes(padded, 3), &back) && back == 127);
    CHECK(pp_bigint_to_i64(pp_bigint_from_signed_bytes(minus_one, 2), &back) && back == -1);
}

/** A `bigint` is converted to and from the integers, and its decimal text. */
static void test_big_int_integers(void) {
    uint8_t bytes[PP_BIGINT_INT_SIZE];
    pp_i128 i128_min = {0, INT64_MIN};
    pp_u128 u128_max = {UINT64_MAX, UINT64_MAX};
    pp_i128 i128 = {0, 0};
    pp_u128 u128 = {0, 0};
    int64_t i64 = 0;
    uint64_t u64 = 0;
    CHECK(pp_bigint_to_i128(pp_bigint_from_i128(i128_min, bytes), &i128));
    CHECK(i128.low == i128_min.low && i128.high == i128_min.high);
    CHECK(pp_bigint_to_u128(pp_bigint_from_u128(u128_max, bytes), &u128));
    CHECK(u128.low == UINT64_MAX && u128.high == UINT64_MAX);
    CHECK(!pp_bigint_to_i128(pp_bigint_from_u128(u128_max, bytes), &i128));
    CHECK(!pp_bigint_to_u128(pp_bigint_from_i64(-1, bytes), &u128));
    CHECK(pp_bigint_to_i64(pp_bigint_from_i64(-1, bytes), &i64) && i64 == -1);
    CHECK(pp_bigint_to_u64(pp_bigint_from_u64(UINT64_MAX, bytes), &u64) && u64 == UINT64_MAX);
    CHECK(!pp_bigint_to_i64(pp_bigint_from_u64(UINT64_MAX, bytes), &i64));
    numbers_check_bigint_text(
        pp_bigint_from_i128(i128_min, bytes),
        "-170141183460469231731687303715884105728"
    );

    pp_arena arena;
    pp_arena_init(&arena);
    pp_bigint value = {NULL, 0};
    const char *past = "340282366920938463463374607431768211456";
    CHECK_OK(pp_bigint_from_text(past, strlen(past), &arena, &value));
    CHECK(!pp_bigint_to_u128(value, &u128));

    // the decimal text
    static const char *const texts[][2] = {
        {"0", "0"},
        {"-0", "0"},
        {"007", "7"},
        {"-129", "-129"},
        {"340282366920938463463374607431768211455", "340282366920938463463374607431768211455"},
        {"-170141183460469231731687303715884105728", "-170141183460469231731687303715884105728"},
        {"1000000000000000000000000000000000000000000000",
         "1000000000000000000000000000000000000000000000"},
    };
    for (size_t i = 0; i < sizeof texts / sizeof texts[0]; i++) {
        if (CHECK_OK(pp_bigint_from_text(texts[i][0], strlen(texts[i][0]), &arena, &value))) {
            CHECK(pp_bigint_is_valid(value));
            numbers_check_bigint_text(value, texts[i][1]);
        }
    }
    static const char *const invalid[] = {"", "-", "+1", "1.0", " 1", "1e3", "--1", "0x10"};
    for (size_t i = 0; i < sizeof invalid / sizeof invalid[0]; i++) {
        pp_error error = pp_bigint_from_text(invalid[i], strlen(invalid[i]), &arena, &value);
        if (!CHECK_ERROR(error, PP_ERROR_INVALID_BIG_INT)) {
            (void)fprintf(stderr, "  text: \"%s\"\n", invalid[i]);
        }
    }

    // many leading zeros do not inflate allocation or break parsing
    {
        char zeros[2048];
        memset(zeros, '0', 2000);
        memcpy(zeros + 2000, "42", 3);
        if (CHECK_OK(pp_bigint_from_text(zeros, 2002, &arena, &value))) {
            numbers_check_bigint_text(value, "42");
        }
        zeros[0] = '-';
        memset(zeros + 1, '0', 2000);
        if (CHECK_OK(pp_bigint_from_text(zeros, 2001, &arena, &value))) {
            numbers_check_bigint_text(value, "0");
        }
    }

    // it is ordered by number
    static const char *const ordered_texts[] = {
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
        "1000000000000000000000000000000",
    };
    pp_bigint ordered[sizeof ordered_texts / sizeof ordered_texts[0]];
    for (size_t i = 0; i < sizeof ordered_texts / sizeof ordered_texts[0]; i++) {
        ordered[i].data = NULL;
        ordered[i].len = 0;
        CHECK_OK(
            pp_bigint_from_text(ordered_texts[i], strlen(ordered_texts[i]), &arena, &ordered[i])
        );
    }
    numbers_check_order(&pp_bigint_type, ordered, sizeof ordered / sizeof ordered[0]);
    pp_arena_free(&arena);
}

/** A `bigint` is its decimal text, and is read from integer numbers too. */
static void test_big_int_json(void) {
    support_check_json(&pp_bigint_type, "\"-129\"", "\"-129\"");
    support_check_json(&pp_bigint_type, "-5", "\"-5\"");
    support_check_json(&pp_bigint_type, "\"0\"", "\"0\"");
    support_check_json_error(&pp_bigint_type, "\"1.5\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_bigint_type, "\"\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_bigint_type, "1.5", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_bigint_type, "\"+1\"", PP_ERROR_JSON_VALUE);
}

const test_case number_tests[] = {
    {"half_conversions", test_half_conversions},
    {"half_validation_and_order", test_half_validation_and_order},
    {"quad_conversions", test_quad_conversions},
    {"quad_text", test_quad_text},
    {"quad_validation_and_order", test_quad_validation_and_order},
    {"float_json", test_float_json},
    {"fixed_decimals", test_fixed_decimals},
    {"fixed_text", test_fixed_text},
    {"fixed_json", test_fixed_json},
    {"probabilities", test_probabilities},
    {"probability_json", test_probability_json},
    {"big_int_encoding", test_big_int_encoding},
    {"big_int_integers", test_big_int_integers},
    {"big_int_json", test_big_int_json},
};

const size_t number_test_count = sizeof number_tests / sizeof number_tests[0];
