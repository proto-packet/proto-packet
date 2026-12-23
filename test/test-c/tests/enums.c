#include "tests.h"

/** A case is its tag number, and its name in JSON. */
static void test_cases(void) {
    test_enums_colors_Color color = test_enums_colors_Color_Blue;
    support_check_encodings(&test_enums_colors_Color_type, &color, "0300", "\"Blue\"");
    test_enums_colors_Level level = test_enums_colors_Level_Max;
    support_check_encodings(&test_enums_colors_Level_type, &level, "ffff", "\"Max\"");
    color = 0;
    size_t len;
    CHECK_ERROR(test_enums_colors_Color_encoded_len(&color, &len), PP_ERROR_INVALID_ENUM);
    support_check_decode_error(&test_enums_colors_Color_type, "0000", PP_ERROR_INVALID_ENUM);
}

/** A case the code doesn't know is kept, and is its tag number in JSON. */
static void test_unknown_cases(void) {
    test_enums_colors_Color color = 9;
    support_check_encodings(&test_enums_colors_Color_type, &color, "0900", "9");
    const pp_type *type = &test_enums_colors_Color_type;
    support_check_json(type, "\"9\"", "9");
    support_check_json(type, "\"2\"", "\"Green\"");
    support_check_json(type, "65535", "65535");
    support_check_json_error(type, "\"Purple\"", PP_ERROR_JSON_UNKNOWN_NAME);
    support_check_json_error(type, "\"09\"", PP_ERROR_JSON_UNKNOWN_NAME);
    support_check_json_error(type, "\"0\"", PP_ERROR_JSON_UNKNOWN_NAME);
    support_check_json_error(type, "0", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "65536", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "-1", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "1.0", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "null", PP_ERROR_JSON_VALUE);
}

/** An optional enum has no presence byte: the tag number 0 is none. */
static void test_optional(void) {
    test_Option_enums_colors_Color color = {false, 0};
    support_check_encodings(&test_Option_enums_colors_Color_type, &color, "0000", "null");
    color.present = true;
    color.value = test_enums_colors_Color_Red;
    support_check_encodings(&test_Option_enums_colors_Color_type, &color, "0100", "\"Red\"");
}

/** A map with enum keys is a JSON object of their names, or of their tag numbers. */
static void test_keys(void) {
    const pp_type *type = &test_Map_enums_colors_Level_enums_colors_Color_type;
    support_check_json(
        type,
        "{\"Max\":\"Red\",\"7\":\"Blue\",\"Low\":9}",
        "{\"Low\":9,\"7\":\"Blue\",\"Max\":\"Red\"}"
    );
    support_check_json_error(type, "{\"Low\":1,\"1\":2}", PP_ERROR_JSON_REPEATED);
}

const test_case enum_tests[] = {
    {"cases", test_cases},
    {"unknown_cases", test_unknown_cases},
    {"optional", test_optional},
    {"keys", test_keys},
};

const size_t enum_test_count = sizeof enum_tests / sizeof enum_tests[0];
