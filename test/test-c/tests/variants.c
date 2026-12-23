#include "tests.h"

/** A case is its tag and its value, and a case without a value is its name in JSON. */
static void test_cases(void) {
    test_variants_empty_cases_Value value = {test_variants_empty_cases_Value_None, {0}};
    support_check_encodings(&test_variants_empty_cases_Value_type, &value, "0100", "\"None\"");
    value.tag = test_variants_empty_cases_Value_Number;
    value.number = 5;
    support_check_encodings(
        &test_variants_empty_cases_Value_type,
        &value,
        "020005000000",
        "{\"Number\":5}"
    );
    value.tag = 0;
    size_t len;
    CHECK_ERROR(
        test_variants_empty_cases_Value_encoded_len(&value, &len),
        PP_ERROR_INVALID_VARIANT
    );
    support_check_decode_error(
        &test_variants_empty_cases_Value_type,
        "0000",
        PP_ERROR_INVALID_VARIANT
    );
    support_check_decode_error(&test_variants_empty_cases_Value_type, "01", PP_ERROR_TOO_SHORT);
    support_check_decode_error(&test_variants_empty_cases_Value_type, "010000", PP_ERROR_TOO_LONG);
}

/** A case the code doesn't know keeps its bytes, and writes them back as they are. */
static void test_unknown_cases(void) {
    uint8_t bytes[] = {0xAA, 0xBB};
    test_variants_empty_cases_Value value = {7, {0}};
    value.unknown.data = bytes;
    value.unknown.len = 2;
    support_check_encodings(
        &test_variants_empty_cases_Value_type,
        &value,
        "0700aabb",
        "{\"7\":\"qrs=\"}"
    );
    value.unknown.len = 0;
    support_check_encodings(&test_variants_empty_cases_Value_type, &value, "0700", "{\"7\":\"\"}");
}

/** A case is read by its name or its tag number, and a variant has one case. */
static void test_json(void) {
    const pp_type *type = &test_variants_empty_cases_Value_type;
    support_check_json(type, "{\"None\":null}", "\"None\"");
    support_check_json(type, "{\"1\":\"\"}", "\"None\"");
    support_check_json(type, "{\"2\":\"BQAAAA==\"}", "{\"Number\":5}");
    support_check_json(type, " { \"Number\" : 5 } ", "{\"Number\":5}");
    support_check_json_error(type, "\"Number\"", PP_ERROR_JSON_UNKNOWN_NAME);
    support_check_json_error(type, "\"Other\"", PP_ERROR_JSON_UNKNOWN_NAME);
    support_check_json_error(type, "{\"Other\":1}", PP_ERROR_JSON_UNKNOWN_NAME);
    support_check_json_error(type, "{\"01\":\"\"}", PP_ERROR_JSON_UNKNOWN_NAME);
    support_check_json_error(type, "{\"1\":\"AA==\"}", PP_ERROR_TOO_LONG);
    support_check_json_error(type, "{}", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "{\"None\":null,\"Number\":5}", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "{\"Number\":null}", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "[\"None\"]", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "1", PP_ERROR_JSON_VALUE);
}

/** A case is a C member in snake case, and its tag is a constant of the variant. */
static void test_names(void) {
    test_variants_cases_IntegerCases value = {test_variants_cases_IntegerCases_Ten, {0}};
    value.ten.low = UINT64_MAX;
    value.ten.high = -1;
    support_check_encodings(
        &test_variants_cases_IntegerCases_type,
        &value,
        "0a00ffffffffffffffffffffffffffffffff",
        "{\"Ten\":\"-1\"}"
    );
}

const test_case variant_tests[] = {
    {"cases", test_cases},
    {"unknown_cases", test_unknown_cases},
    {"json", test_json},
    {"names", test_names},
};

const size_t variant_test_count = sizeof variant_tests / sizeof variant_tests[0];
