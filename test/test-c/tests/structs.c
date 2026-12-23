#include "tests.h"

/** A struct of plain fields is its fields in declaration order, with no padding. */
static void test_plain(void) {
    test_structs_plain_Vector vector = {1.0F, 2.0F, 3.0F};
    support_check_encodings(
        &test_structs_plain_Vector_type,
        &vector,
        "0000803f0000004000004040",
        "{\"x\":1.0,\"y\":2.0,\"z\":3.0}"
    );
    test_structs_plain_Padded padded = {1, 2};
    support_check_encodings(
        &test_structs_plain_Padded_type,
        &padded,
        "0102000000",
        "{\"small\":1,\"large\":2}"
    );
    uint8_t buffer[16];
    size_t len = 0;
    CHECK_OK(test_structs_plain_Vector_encode(&vector, buffer, sizeof buffer, &len));
    CHECK(len == 12);
    CHECK_ERROR(test_structs_plain_Vector_encode(&vector, buffer, 11, &len), PP_ERROR_TOO_SHORT);
    CHECK(len == 12);
}

/** An empty struct has no bytes, and is an empty JSON object. */
static void test_empty(void) {
    test_structs_empty_Empty empty = {0};
    support_check_encodings(&test_structs_empty_Empty_type, &empty, "", "{}");
    support_check_decode_error(&test_structs_empty_Empty_type, "00", PP_ERROR_TOO_LONG);
}

/** An optional field is absent or present, and an absent one isn't in the JSON. */
static void test_optional_fields(void) {
    test_levels_structs_Bud bud = {{false, {0}}};
    support_check_encodings(&test_levels_structs_Bud_type, &bud, "0000000000", "{}");
    bud.leaf.present = true;
    bud.leaf.value.value = 7;
    support_check_encodings(
        &test_levels_structs_Bud_type,
        &bud,
        "0700000001",
        "{\"leaf\":{\"value\":7}}"
    );
    support_check_json(&test_levels_structs_Bud_type, "{\"leaf\":null}", "{}");
    support_check_json_error(
        &test_levels_structs_Bud_type,
        "{\"leaf\":null,\"leaf\":null}",
        PP_ERROR_JSON_REPEATED
    );
    support_check_json_error(
        &test_levels_structs_Bud_type,
        "{\"leaf\":null,\"leaf\":{\"value\":7}}",
        PP_ERROR_JSON_REPEATED
    );
    support_check_json_error(
        &test_levels_structs_Bud_type,
        "{\"leaf\":{\"value\":7},\"leaf\":null}",
        PP_ERROR_JSON_REPEATED
    );
    support_check_json(&test_levels_structs_Bud_type, "[null]", "{}");
    support_check_json(
        &test_levels_structs_Bud_type,
        "[{\"value\":7}]",
        "{\"leaf\":{\"value\":7}}"
    );
    support_check_decode_error(
        &test_levels_structs_Bud_type,
        "0700000000",
        PP_ERROR_INVALID_OPTIONAL
    );
    support_check_decode_error(
        &test_levels_structs_Bud_type,
        "0700000003",
        PP_ERROR_INVALID_BIT_PADDING
    );
}

/** A required field must be in the JSON, once, and a field the reader doesn't know is skipped. */
static void test_json_fields(void) {
    const pp_type *type = &test_structs_nested_Point_type;
    support_check_json(type, "{\"y\":2,\"x\":1}", "{\"x\":1,\"y\":2}");
    support_check_json(type, "{\"x\":1,\"z\":[{\"a\":[1,{}]}],\"y\":2}", "{\"x\":1,\"y\":2}");
    support_check_json(type, "[1,2]", "{\"x\":1,\"y\":2}");
    support_check_json_error(type, "{\"x\":1}", PP_ERROR_JSON_MISSING_FIELD);
    support_check_json_error(type, "{\"x\":1,\"y\":2,\"x\":1}", PP_ERROR_JSON_REPEATED);
    support_check_json_error(type, "{\"x\":1,\"y\":null}", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "[1]", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "[1,2,3]", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "{\"x\":1,\"y\":2,}", PP_ERROR_JSON_SYNTAX);
    support_check_json_error(type, "{\"x\":1,\"y\":2} x", PP_ERROR_JSON_SYNTAX);
    support_check_json_error(type, "\"x\"", PP_ERROR_JSON_VALUE);
}

/** A set is in increasing order with no repeated elements, and JSON is sorted as it is read. */
static void test_sets(void) {
    uint32_t elements[] = {3, 1, 2};
    test_structs_sets_SetFields fields = {0};
    fields.one.data = elements;
    fields.one.len = 3;
    size_t len;
    CHECK_ERROR(test_structs_sets_SetFields_encoded_len(&fields, &len), PP_ERROR_INVALID_SET);
    CHECK_OK(pp_sort(&test_Set_u32_type, &fields.one));
    CHECK(elements[0] == 1 && elements[1] == 2 && elements[2] == 3);
    CHECK_OK(test_structs_sets_SetFields_encoded_len(&fields, &len));
    elements[2] = 2;
    CHECK_ERROR(pp_sort(&test_Set_u32_type, &fields.one), PP_ERROR_INVALID_SET);

    const pp_type *type = &test_Set_string_type;
    support_check_json(type, "[\"b\",\"a\",\"ab\"]", "[\"a\",\"ab\",\"b\"]");
    support_check_json_error(type, "[\"b\",\"a\",\"b\"]", PP_ERROR_JSON_REPEATED);
    support_check_json(&test_Set_u8_type, "[3,1]", "[1,3]");
}

/** A map is in increasing order of its keys, which are text keys of a JSON object or pairs. */
static void test_maps(void) {
    test_Map_u32_u64_Entry entries[] = {{2, 20}, {1, 10}};
    test_Map_u32_u64 map = {entries, 2};
    size_t len;
    CHECK_ERROR(pp_encoded_len(&test_Map_u32_u64_type, &map, &len), PP_ERROR_INVALID_MAP);
    CHECK_OK(pp_sort(&test_Map_u32_u64_type, &map));
    CHECK(entries[0].key == 1 && entries[0].value == 10 && entries[1].key == 2);
    support_check_encodings(
        &test_Map_u32_u64_type,
        &map,
        "0c00000001000000020000000a000000000000001400000000000000",
        "{\"1\":\"10\",\"2\":\"20\"}"
    );

    const pp_type *type = &test_Map_u32_u64_type;
    support_check_json(type, "{\"2\":20,\"1\":\"10\"}", "{\"1\":\"10\",\"2\":\"20\"}");
    support_check_json_error(type, "{\"1\":1,\"1\":2}", PP_ERROR_JSON_REPEATED);
    support_check_json_error(type, "{\"01\":1}", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "{\"1 \":1}", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "{\"-1\":1}", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "{\"1.0\":1}", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "{\"\\u0031\":1}", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "[[1,1]]", PP_ERROR_JSON_VALUE);

    const pp_type *pairs = &test_Map_structs_nested_Point_structs_types_SpecialTypes_type;
    support_check_json(pairs, "[]", "[]");
    support_check_json_error(pairs, "{}", PP_ERROR_JSON_VALUE);
    support_check_json_error(pairs, "[[{\"x\":1,\"y\":2}]]", PP_ERROR_JSON_VALUE);
}

/** A bitset is its bits and a marker bit, and a list of `bool` values in JSON. */
static void test_bitsets(void) {
    uint8_t bits[] = {0xFF, 0x05};
    pp_bitset bitset = {bits, 10};
    support_check_encodings(
        &pp_bitset_type,
        &bitset,
        "ff05",
        "[true,true,true,true,true,true,true,true,true,false]"
    );
    bits[1] = 0xF9;
    support_check_encodings(
        &pp_bitset_type,
        &bitset,
        "ff05",
        "[true,true,true,true,true,true,true,true,true,false]"
    );
    pp_bitset empty = {NULL, 0};
    support_check_encodings(&pp_bitset_type, &empty, "", "[]");
    pp_bitset eight = {bits, 8};
    support_check_encodings(
        &pp_bitset_type,
        &eight,
        "ff01",
        "[true,true,true,true,true,true,true,true]"
    );
    support_check_decode_error(&pp_bitset_type, "01", PP_ERROR_INVALID_BIT_PADDING);
    support_check_decode_error(&pp_bitset_type, "ff00", PP_ERROR_INVALID_BIT_PADDING);
    support_check_json_error(&pp_bitset_type, "[1]", PP_ERROR_JSON_VALUE);
}

/** A time of day is less than a day, and `HH:MM:SS` with a fraction of up to 9 digits in JSON. */
static void test_times_of_day(void) {
    pp_timeofday time = 3723000000000U + 500000000U;
    support_check_encodings(&pp_timeofday_type, &time, "0013e5f162030000", "\"01:02:03.5\"");
    pp_timeofday day = 86400000000000U;
    size_t len;
    CHECK_ERROR(pp_encoded_len(&pp_timeofday_type, &day, &len), PP_ERROR_INVALID_TIME_OF_DAY);
    support_check_decode_error(
        &pp_timeofday_type,
        "00004f91944e0000",
        PP_ERROR_INVALID_TIME_OF_DAY
    );
    support_check_json(&pp_timeofday_type, "\"23:59:59.999999999\"", "\"23:59:59.999999999\"");
    support_check_json(&pp_timeofday_type, "\"00:00:00.000\"", "\"00:00:00\"");
    support_check_json_error(&pp_timeofday_type, "\"24:00:00\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_timeofday_type, "\"1:02:03\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_timeofday_type, "\"01:02:03.\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_timeofday_type, "\"01:02:03.0123456789\"", PP_ERROR_JSON_VALUE);
}

/** A date is days since 1970-01-01, and an ISO 8601 date in JSON, with a sign past 4 digits. */
static void test_dates(void) {
    pp_date date = 19782;
    support_check_encodings(&pp_date_type, &date, "464d0000", "\"2024-02-29\"");
    pp_date before = -719529;
    support_check_encodings(&pp_date_type, &before, "5705f5ff", "\"-0001-12-31\"");
    pp_date most = INT32_MAX;
    support_check_encodings(&pp_date_type, &most, "ffffff7f", "\"+5881580-07-11\"");
    pp_date least = INT32_MIN;
    support_check_encodings(&pp_date_type, &least, "00000080", "\"-5877641-06-23\"");
    support_check_json_error(&pp_date_type, "\"2023-02-29\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_date_type, "\"+2024-02-29\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_date_type, "\"12024-02-29\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_date_type, "\"+05881580-07-11\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_date_type, "\"+5881580-07-12\"", PP_ERROR_JSON_VALUE);
    support_check_json_error(&pp_date_type, "\"2024-2-29\"", PP_ERROR_JSON_VALUE);
}

/** A struct that holds an array of itself points to its first element. */
static void test_boxed_arrays(void) {
    test_boxing_Fork branches[2] = {{1, NULL}, {2, NULL}};
    test_boxing_Fork fork = {0, branches};
    pp_arena arena;
    pp_arena_init(&arena);
    pp_bytes bytes;
    if (CHECK_OK(test_boxing_Fork_encode_arena(&fork, &arena, &bytes))) {
        test_boxing_Fork decoded;
        CHECK_OK(test_boxing_Fork_decode(bytes.data, bytes.len, &arena, &decoded));
        if (CHECK(decoded.branches != NULL)) {
            CHECK(decoded.branches[1].value == 2);
            CHECK(decoded.branches[0].branches == NULL);
        }
    }
    pp_arena_free(&arena);
}

const test_case struct_tests[] = {
    {"plain", test_plain},
    {"empty", test_empty},
    {"optional_fields", test_optional_fields},
    {"json_fields", test_json_fields},
    {"sets", test_sets},
    {"maps", test_maps},
    {"bitsets", test_bitsets},
    {"times_of_day", test_times_of_day},
    {"dates", test_dates},
    {"boxed_arrays", test_boxed_arrays},
};

const size_t struct_test_count = sizeof struct_tests / sizeof struct_tests[0];
