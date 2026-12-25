#include "tests.h"

/** An integer of 32 bits or less is a JSON number in its range. */
static void test_small_integers(void) {
    support_check_json(&pp_u8_type, "255", "255");
    support_check_json(&pp_i32_type, "-2147483648", "-2147483648");
    support_check_json(&pp_u32_type, "4294967295", "4294967295");
    support_check_json_error(&pp_u8_type, "256", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_u8_type, "-1", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_u8_type, "-0", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_u8_type, "1.0", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_u8_type, "1e0", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_u8_type, "\"1\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_i8_type, "128", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_u8_type, "01", PP_ERROR_JSON_SYNTAX);
}

/** An integer of 64 bits or more is text, and is read from text or a number. */
static void test_large_integers(void) {
    support_check_json(&pp_u64_type, "18446744073709551615", "\"18446744073709551615\"");
    support_check_json(&pp_u64_type, "\"007\"", "\"7\"");
    support_check_json_error(&pp_u64_type, "\"+007\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_i64_type, "\"+7\"", PP_ERROR_JSON_VALUE);
    support_check_json(&pp_i64_type, "-9223372036854775808", "\"-9223372036854775808\"");
    support_check_json(&pp_i64_type, "\"-9223372036854775808\"", "\"-9223372036854775808\"");
    support_check_json_error(&pp_u64_type, "\"18446744073709551616\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_u64_type, "18446744073709551616", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_u64_type, "\"-0\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_u64_type, "\" 1\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_u64_type, "\"\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_i64_type, "9223372036854775808", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_i64_type, "1.5", PP_ERROR_JSON_VALUE);
    const char *u128_max = "\"340282366920938463463374607431768211455\"";
    support_check_json(&pp_u128_type, u128_max, u128_max);
    support_check_json(&pp_u128_type, "5", "\"5\"");
    support_check_json_error(
        &pp_u128_type,
        "\"340282366920938463463374607431768211456\"",
        PP_ERROR_JSON_VALUE
    );
    support_check_json_error(&pp_u128_type, "-5", PP_ERROR_JSON_VALUE);
    const char *i128_min = "\"-170141183460469231731687303715884105728\"";
    support_check_json(&pp_i128_type, i128_min, i128_min);
    support_check_json(&pp_i128_type, "-5", "\"-5\"");
    support_check_json_error(
        &pp_i128_type,
        "\"170141183460469231731687303715884105728\"",
        PP_ERROR_JSON_VALUE
    );
    support_check_json(&pp_duration_type, "-1", "\"-1\"");
}

/** A float is its shortest text that reads back, and `NaN` or an infinity is text. */
static void test_floats(void) {
    support_check_json(&pp_f64_type, "0.1", "0.1");
    support_check_json(&pp_f64_type, "-0.0", "0.0");
    support_check_json(&pp_f64_type, "1e21", "1e+21");
    support_check_json(&pp_f64_type, "1e16", "1e+16");
    support_check_json(&pp_f64_type, "1e15", "1000000000000000.0");
    support_check_json(&pp_f64_type, "0.00001", "0.00001");
    support_check_json(&pp_f64_type, "0.000001", "1e-6");
    support_check_json(&pp_f64_type, "123456789012345680000", "1.2345678901234568e+20");
    support_check_json(&pp_f64_type, "5e-324", "5e-324");
    support_check_json(&pp_f64_type, "1e-400", "0.0");
    support_check_json(&pp_f64_type, "\"NaN\"", "\"NaN\"");
    support_check_json(&pp_f64_type, "\"-Infinity\"", "\"-Infinity\"");
    support_check_json(&pp_f32_type, "0.1", "0.1");
    support_check_json(&pp_f32_type, "16777217", "16777216.0");
    support_check_json(&pp_f32_type, "1e13", "1e+13");
    support_check_json(&pp_f32_type, "1e12", "1000000000000.0");
    support_check_json(&pp_f32_type, "3.4028235e38", "3.4028235e+38");
    support_check_json(&pp_f32_type, "-0.0", "0.0");
    support_check_json(&pp_f32_type, "-1e-50", "0.0");
    {
        pp_arena arena;
        pp_arena_init(&arena);
        float f = 1.0F;
        CHECK_OK(pp_read_json(&pp_f32_type, "-1e-50", 6, &arena, &f));
        uint32_t bits = 0;
        memcpy(&bits, &f, sizeof bits);
        CHECK(bits == 0);
        pp_arena_free(&arena);
    }
    support_check_json_error(&pp_f32_type, "3.4028236e38", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_f64_type, "1e309", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_f64_type, "\"nan\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_f64_type, "\"1.5\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_f64_type, "1.", PP_ERROR_JSON_SYNTAX);
    support_check_json_error(&pp_f64_type, ".5", PP_ERROR_JSON_SYNTAX);
    support_check_json_error(&pp_f64_type, "1e", PP_ERROR_JSON_SYNTAX);
    support_check_json_error(&pp_f64_type, "+1", PP_ERROR_JSON_SYNTAX);
    support_check_json_error(&pp_f64_type, "-", PP_ERROR_JSON_SYNTAX);
}

/** Checks that the `f64` of the `bits` is the JSON `text`, which reads back as it. */
static void json_check_f64(uint64_t bits, const char *text) {
    double value;
    memcpy(&value, &bits, sizeof value);
    pp_arena arena;
    pp_arena_init(&arena);
    double read = 0;
    CHECK_OK(pp_read_json(&pp_f64_type, text, strlen(text), &arena, &read));
    CHECK(read == value);
    pp_string written = {NULL, 0};
    CHECK_OK(pp_write_json_arena(&pp_f64_type, &value, &arena, &written));
    CHECK(written.len == strlen(text) && memcmp(written.data, text, written.len) == 0);
    pp_arena_free(&arena);
}

/** Checks that the `f32` of the `bits` is the JSON `text`, which reads back as it. */
static void json_check_f32(uint32_t bits, const char *text) {
    float value;
    memcpy(&value, &bits, sizeof value);
    pp_arena arena;
    pp_arena_init(&arena);
    float read = 0;
    CHECK_OK(pp_read_json(&pp_f32_type, text, strlen(text), &arena, &read));
    CHECK(read == value);
    pp_string written = {NULL, 0};
    CHECK_OK(pp_write_json_arena(&pp_f32_type, &value, &arena, &written));
    CHECK(written.len == strlen(text) && memcmp(written.data, text, written.len) == 0);
    pp_arena_free(&arena);
}

/** A float halfway between two decimals of its length is the closest one, as Rust writes it. */
static void test_float_ties(void) {
    json_check_f64(0x42D7CE91E5906136, "104703913771396.84");
    json_check_f64(0xC2D7CE91E5906136, "-104703913771396.84");
    json_check_f64(0x42F6B3D3CDBDF613, "399385734930273.2");
    json_check_f64(0x428C3D9A05DAF810, "3881362832223.008");
    json_check_f64(0xDC1B77AE0BF34DAD, "-4.9911105725155504e+135");
    json_check_f64(0x0000DC20ACF37CB2, "1.195801404122866e-309");
    json_check_f64(0x000C72B2A99DE6ED, "1.7311128402562314e-308");
    json_check_f32(0x480DCC74, "145201.81");
    json_check_f32(0x0BF34DAD, "9.371707e-32");
    json_check_f32(0x4967693F, "947859.94");
    json_check_f32(0x5461ECD0, "3881362800000.0");
}

/** A string is UTF-8 with the escapes of serde_json, and a `char` is one character of it. */
static void test_strings(void) {
    support_check_json(
        &pp_string_type,
        "\"\\u0001\\u001F\\\"\\\\\\b\\f\\n\\r\\t\\/\\u00e9\xc3\xa9\x7f\"",
        "\"\\u0001\\u001f\\\"\\\\\\b\\f\\n\\r\\t/\xc3\xa9\xc3\xa9\x7f\""
    );
    support_check_json(&pp_string_type, "\"\\ud83d\\ude00\"", "\"\xf0\x9f\x98\x80\"");
    support_check_json(&pp_string_type, "\"\\u0000\"", "\"\\u0000\"");
    support_check_json_error(&pp_string_type, "\"\\ud83d\"", PP_ERROR_JSON_SYNTAX);
    support_check_json_error(&pp_string_type, "\"\\ude00\"", PP_ERROR_JSON_SYNTAX);
    support_check_json_error(&pp_string_type, "\"\\x\"", PP_ERROR_JSON_SYNTAX);
    support_check_json_error(&pp_string_type, "\"\t\"", PP_ERROR_JSON_SYNTAX);
    support_check_json_error(&pp_string_type, "\"a", PP_ERROR_JSON_SYNTAX);
    support_check_json_error(&pp_string_type, "\"\xff\"", PP_ERROR_INVALID_UTF8);
    support_check_json(&pp_char_type, "\"\\ud83d\\ude00\"", "\"\xf0\x9f\x98\x80\"");
    support_check_json_error(&pp_char_type, "\"ab\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_char_type, "\"\"", PP_ERROR_JSON_VALUE);
}

/** A UUID is lowercase and hyphenated, and is read in any form of Rust's `uuid` crate. */
static void test_uuids(void) {
    const char *text = "\"67e55044-10b1-426f-9247-bb680e5fe0c8\"";
    support_check_json(&pp_uuid_type, text, text);
    support_check_json(&pp_uuid_type, "\"67E5504410B1426F9247BB680E5FE0C8\"", text);
    support_check_json(&pp_uuid_type, "\"{67e55044-10b1-426f-9247-bb680e5fe0c8}\"", text);
    support_check_json(&pp_uuid_type, "\"URN:uuid:67e55044-10b1-426f-9247-bb680e5fe0c8\"", text);
    support_check_json_error(
        &pp_uuid_type,
        "\"67e55044-10b1-426f-9247-bb680e5fe0c\"",
        PP_ERROR_JSON_VALUE
    );
    support_check_json_error(
        &pp_uuid_type,
        "\"67e5504410b1-426f-9247-bb680e5fe0c8a\"",
        PP_ERROR_JSON_VALUE
    );
}

/** A list of `u8` values is base 64 with padding, which is read strictly. */
static void test_bytes(void) {
    const pp_type *type = &test_List_u8_type;
    support_check_json(type, "\"AQID\"", "\"AQID\"");
    support_check_json(type, "\"AQI=\"", "\"AQI=\"");
    support_check_json(type, "\"AQ==\"", "\"AQ==\"");
    support_check_json(type, "\"\"", "\"\"");
    support_check_json(type, "\"\\u0041Q==\"", "\"AQ==\"");
    support_check_json_error(type, "\"AQ\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "\"AR==\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "\"A===\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "\"AQ==AQ==\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "\"AQ-_\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "[1,2]", PP_ERROR_JSON_VALUE);
    support_check_json(&test_Set_u8_type, "[2,1]", "[1,2]");
    support_check_json(&test_Array3_u8_type, "\"AQID\"", "\"AQID\"");
    support_check_json_error(&test_Array3_u8_type, "\"AQIDBAUG\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(&test_Array3_u8_type, "\"AQI=\"", PP_ERROR_JSON_VALUE);
}

/** An option is `null` or its value, and an option of an option is a list of 0 or 1 values. */
static void test_options(void) {
    const pp_type *type = &test_Option_Option_u8_type;
    support_check_json(type, "[]", "[]");
    support_check_json(type, "[null]", "[null]");
    support_check_json(type, "[1]", "[1]");
    support_check_json_error(type, "null", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "[1,2]", PP_ERROR_JSON_VALUE);
    support_check_json(&test_Option_u8_type, "null", "null");
    support_check_json_error(&test_Option_u8_type, "nul", PP_ERROR_JSON_SYNTAX);
}

/** A name is compared to its end, so one with a NUL after it is another name. */
static void test_names(void) {
    const pp_type *type = &test_structs_nested_Point_type;
    support_check_json(type, "{\"x\":1,\"x\\u0000\":3,\"y\":2}", "{\"x\":1,\"y\":2}");
    support_check_json_error(type, "{\"x\\u0000\":1,\"y\":2}", PP_ERROR_JSON_MISSING_FIELD);
    support_check_json_error(type, "{\"x\\u0000x\":1,\"y\":2}", PP_ERROR_JSON_MISSING_FIELD);
    support_check_json(&test_services_GreetRequest_type, "{\"name\\u0000\":\"a\"}", "{}");
    type = &test_enums_colors_Color_type;
    support_check_json_error(type, "\"Red\\u0000\"", PP_ERROR_JSON_UNKNOWN_NAME);
    type = &test_variants_empty_cases_Value_type;
    support_check_json_error(type, "\"None\\u0000\"", PP_ERROR_JSON_UNKNOWN_NAME);
    support_check_json_error(type, "{\"Number\\u0000\":5}", PP_ERROR_JSON_UNKNOWN_NAME);
    support_check_json_error(&pp_f64_type, "\"NaN\\u0000\"", PP_ERROR_JSON_VALUE);
}

/** JSON may have whitespace between its tokens, and nothing after its value. */
static void test_syntax(void) {
    const pp_type *type = &test_structs_nested_Point_type;
    support_check_json(type, " \t\r\n{ \"x\" : 1 , \"y\" : 2 } \n", "{\"x\":1,\"y\":2}");
    support_check_json_error(type, "{\"x\":1 \"y\":2}", PP_ERROR_JSON_SYNTAX);
    support_check_json_error(type, "{\"x\" 1,\"y\":2}", PP_ERROR_JSON_SYNTAX);
    support_check_json_error(type, "{x:1,y:2}", PP_ERROR_JSON_SYNTAX);
    support_check_json_error(type, "", PP_ERROR_JSON_SYNTAX);
    support_check_json_error(&pp_bool_type, "tru", PP_ERROR_JSON_SYNTAX);
    support_check_json_error(&pp_bool_type, "True", PP_ERROR_JSON_SYNTAX);
    support_check_json_error(&pp_bool_type, "true false", PP_ERROR_JSON_SYNTAX);
    pp_arena arena;
    pp_arena_init(&arena);
    bool value;
    CHECK_ERROR(pp_read_json(&pp_bool_type, "true\0", 5, &arena, &value), PP_ERROR_JSON_SYNTAX);
    pp_arena_free(&arena);
}

const test_case json_tests[] = {
    {"small_integers", test_small_integers},
    {"large_integers", test_large_integers},
    {"floats", test_floats},
    {"float_ties", test_float_ties},
    {"strings", test_strings},
    {"uuids", test_uuids},
    {"bytes", test_bytes},
    {"options", test_options},
    {"names", test_names},
    {"syntax", test_syntax},
};

const size_t json_test_count = sizeof json_tests / sizeof json_tests[0];
