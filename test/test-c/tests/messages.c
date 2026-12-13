#include "tests.h"

/** The bytes of a `VersionTwo` with all its fields: `is_new`, `id`, `score`, `name` & `notes`. */
static const char *const messages_two =
    "00001f000000000000001100000015000000190000001a00000001070000000000c03f6e0100000078";

/** The JSON of a `VersionOne` read from the bytes of a `VersionTwo`. */
static const char *const messages_one_json =
    "{\"id\":7,\"name\":\"n\",\"1\":\"AQ==\",\"3\":\"AADAPw==\",\"5\":\"AQAAAHg=\"}";

/** A message keeps the fields it doesn't know, & writes them back as they are. */
static void test_unknown_fields(void) {
    uint8_t bytes[64];
    size_t len = support_from_hex(messages_two, bytes, sizeof bytes);
    pp_arena arena;
    pp_arena_init(&arena);
    test_messages_versions_VersionOne one;
    if (CHECK_OK(test_messages_versions_VersionOne_decode(bytes, len, &arena, &one))) {
        CHECK(one.id.present && one.id.value == 7);
        CHECK(one.name.present && one.name.value.len == 1 && one.name.value.data[0] == 'n');
        CHECK(one.unknown_fields.len == 3);
        CHECK(one.unknown_fields.data[0].tag == 1 && one.unknown_fields.data[2].tag == 5);
        support_check_encodings(
            &test_messages_versions_VersionOne_type,
            &one,
            messages_two,
            messages_one_json
        );

        one.id.present = false;
        one.name.value = support_string("changed");
        pp_bytes changed;
        test_messages_versions_VersionTwo two;
        CHECK_OK(test_messages_versions_VersionOne_encode_arena(&one, &arena, &changed));
        CHECK_OK(test_messages_versions_VersionTwo_decode(changed.data, changed.len, &arena, &two));
        CHECK(!two.id.present && two.is_new.present && two.is_new.value);
        CHECK(two.score.present && two.score.value == 1.5F);
        CHECK(two.notes.present && two.notes.value.len == 1);
        CHECK(two.name.present && two.name.value.len == 7);
        CHECK(two.unknown_fields.len == 0);
    }
    pp_arena_free(&arena);
}

/** The unknown fields are in increasing tag order, & none has the tag of a known field. */
static void test_unknown_field_order(void) {
    uint8_t value[] = {1};
    pp_unknown_field fields[] = {{3, {value, 1}}, {1, {value, 1}}};
    test_messages_versions_VersionOne one = {{false, 0}, {false, {NULL, 0}}, {fields, 2}};
    size_t len;
    CHECK_ERROR(
        test_messages_versions_VersionOne_encoded_len(&one, &len),
        PP_ERROR_INVALID_MESSAGE
    );
    fields[0].tag = 2;
    CHECK_ERROR(
        test_messages_versions_VersionOne_encoded_len(&one, &len),
        PP_ERROR_INVALID_MESSAGE
    );
    fields[0].tag = 0;
    CHECK_ERROR(
        test_messages_versions_VersionOne_encoded_len(&one, &len),
        PP_ERROR_INVALID_MESSAGE
    );
    fields[0].tag = 1;
    fields[1].tag = 3;
    CHECK_OK(test_messages_versions_VersionOne_encoded_len(&one, &len));
    char json[64];
    CHECK_OK(test_messages_versions_VersionOne_write_json(&one, json, sizeof json, &len));
    CHECK(strcmp(json, "{\"1\":\"AQ==\",\"3\":\"AQ==\"}") == 0);
}

/** A field is read by its name or its tag number, & an unknown tag number is an unknown field. */
static void test_json_keys(void) {
    const pp_type *type = &test_messages_versions_VersionOne_type;
    support_check_json(type, "{\"2\":\"BwAAAA==\"}", "{\"id\":7}");
    support_check_json(type, "{\"9\":\"\",\"7\":\"AQ==\"}", "{\"7\":\"AQ==\",\"9\":\"\"}");
    support_check_json(type, "{\"other\":[1,{\"a\":null}],\"02\":1,\"0\":2,\"65536\":3}", "{}");
    support_check_json_error(type, "{\"id\":7,\"id\":null}", PP_ERROR_JSON_REPEATED);
    support_check_json_error(type, "{\"id\":null,\"id\":7}", PP_ERROR_JSON_REPEATED);
    support_check_json_error(type, "{\"id\":null,\"id\":null}", PP_ERROR_JSON_REPEATED);
    support_check_json_error(type, "{\"id\":null,\"2\":\"BwAAAA==\"}", PP_ERROR_JSON_REPEATED);
    support_check_json_error(type, "{\"id\":7,\"2\":\"BwAAAA==\"}", PP_ERROR_JSON_REPEATED);
    support_check_json_error(type, "{\"id\":7,\"id\":8}", PP_ERROR_JSON_REPEATED);
    support_check_json_error(type, "{\"7\":\"AQ==\",\"7\":\"AQ==\"}", PP_ERROR_JSON_REPEATED);
    support_check_json_error(type, "{\"2\":\"BwAA\"}", PP_ERROR_TOO_SHORT);
    support_check_json_error(type, "{\"7\":\"AQ\"}", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "{\"7\":1}", PP_ERROR_JSON_VALUE);
    support_check_json_error(type, "[]", PP_ERROR_JSON_VALUE);
}

/** An empty message has no bytes, & a field of tag 65535 is past the bits of tags 1 to 64. */
static void test_tags(void) {
    test_messages_tags_EdgeTags tags = {{false, 0}, {false, 0}, {NULL, 0}};
    support_check_encodings(&test_messages_tags_EdgeTags_type, &tags, "", "{}");
    tags.max.present = true;
    tags.max.value = 2;
    support_check_encodings(
        &test_messages_tags_EdgeTags_type,
        &tags,
        "01000000000000000000ffff02000000",
        "{\"max\":2}"
    );
    support_check_decode_error(&test_messages_tags_EdgeTags_type, "0000", PP_ERROR_TOO_SHORT);
    support_check_decode_error(
        &test_messages_tags_EdgeTags_type,
        "00000000000000000000",
        PP_ERROR_INVALID_MESSAGE
    );
    // high_count > 65535 - 64 is rejected as invalid message before checking header length
    support_check_decode_error(
        &test_messages_tags_EdgeTags_type,
        "c0ff0000000000000000",
        PP_ERROR_INVALID_MESSAGE
    );
    CHECK_ERROR(pp_compare(&test_messages_tags_EdgeTags_type, &tags, &tags, NULL), PP_ERROR_NULL);
}

/** A field named like a C keyword or the unknown fields has a `_` in C, & its name in JSON. */
static void test_names(void) {
    test_messages_names_FunctionNames names = {0};
    names.default_.present = true;
    names.default_.value = 1;
    names.unknown_fields_.present = true;
    names.unknown_fields_.value = 5;
    char json[128];
    size_t len;
    CHECK_OK(test_messages_names_FunctionNames_write_json(&names, json, sizeof json, &len));
    CHECK(strcmp(json, "{\"default\":1,\"unknown_fields\":5}") == 0);
}

const test_case message_tests[] = {
    {"unknown_fields", test_unknown_fields},
    {"unknown_field_order", test_unknown_field_order},
    {"json_keys", test_json_keys},
    {"tags", test_tags},
    {"names", test_names},
};

const size_t message_test_count = sizeof message_tests / sizeof message_tests[0];
