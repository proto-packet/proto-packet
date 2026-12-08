#include "tests.h"

/** An arena of a buffer gives memory out of the buffer, & fails when it is full. */
static void test_buffer_arena(void) {
    pp_arena write_arena;
    pp_arena_init(&write_arena);
    test_structs_types_SpecialTypes special = {{{0}}, {"hello", 5}};
    pp_bytes bytes;
    if (CHECK_OK(test_structs_types_SpecialTypes_encode_arena(&special, &write_arena, &bytes))) {
        _Alignas(max_align_t) uint8_t buffer[64];
        pp_arena arena;
        pp_arena_init_buffer(&arena, buffer, 5);
        test_structs_types_SpecialTypes value;
        CHECK_ERROR(
            test_structs_types_SpecialTypes_decode(bytes.data, bytes.len, &arena, &value),
            PP_ERROR_OUT_OF_MEMORY
        );
        CHECK(value.two.data == NULL && value.two.len == 0);
        pp_arena_init_buffer(&arena, buffer, sizeof buffer);
        CHECK_OK(test_structs_types_SpecialTypes_decode(bytes.data, bytes.len, &arena, &value));
        CHECK(value.two.len == 5 && memcmp(value.two.data, "hello", 6) == 0);
        CHECK((const void *)value.two.data == (const void *)buffer);
        pp_arena_free(&arena);
        CHECK(arena.used == 0);
    }
    pp_arena_free(&write_arena);
}

/** An arena that grows gives memory larger than its blocks a block of its own. */
static void test_growing_arena(void) {
    pp_arena arena;
    pp_arena_init(&arena);
    uint8_t *small = pp_arena_alloc(&arena, 16, 8);
    uint8_t *large = pp_arena_alloc(&arena, 100000, 16);
    uint8_t *next = pp_arena_alloc(&arena, 16, 8);
    if (CHECK(small != NULL && large != NULL && next != NULL)) {
        CHECK(next == small + 16);
        CHECK(((uintptr_t)large & 15) == 0);
        memset(large, 1, 100000);
    }
    CHECK(pp_arena_alloc(&arena, 1, 3) == NULL);
    pp_arena_free(&arena);
    CHECK(arena.blocks == NULL && arena.data == NULL);
}

/** A value encoded to a buffer that is too short has the length it needs. */
static void test_encode_buffers(void) {
    test_messages_versions_VersionOne one = {{true, 7}, {true, {"n", 1}}, {NULL, 0}};
    uint8_t buffer[32];
    size_t len = 0;
    CHECK_ERROR(test_messages_versions_VersionOne_encode(&one, NULL, 0, &len), PP_ERROR_TOO_SHORT);
    CHECK(len == 19);
    CHECK_ERROR(
        test_messages_versions_VersionOne_encode(&one, buffer, 18, &len),
        PP_ERROR_TOO_SHORT
    );
    CHECK(len == 19);
    CHECK_OK(test_messages_versions_VersionOne_encode(&one, buffer, 19, &len));
    CHECK_ERROR(test_messages_versions_VersionOne_encode(&one, NULL, 19, &len), PP_ERROR_NULL);
    test_messages_versions_VersionOne decoded;
    pp_arena arena;
    pp_arena_init(&arena);
    CHECK_OK(test_messages_versions_VersionOne_decode(buffer, 19, &arena, &decoded));
    CHECK(decoded.id.value == 7 && decoded.name.value.len == 1);
    pp_arena_free(&arena);
}

/** The JSON of a value written to a buffer that is too short has the length it needs. */
static void test_json_buffers(void) {
    test_structs_nested_Point point = {1, 2};
    char buffer[16];
    size_t len = 0;
    CHECK_ERROR(test_structs_nested_Point_write_json(&point, buffer, 5, &len), PP_ERROR_TOO_SHORT);
    CHECK(len == 13 && strcmp(buffer, "{\"x\"") == 0);
    CHECK_ERROR(test_structs_nested_Point_write_json(&point, buffer, 13, &len), PP_ERROR_TOO_SHORT);
    CHECK_OK(test_structs_nested_Point_write_json(&point, buffer, 14, &len));
    CHECK(len == 13 && strcmp(buffer, "{\"x\":1,\"y\":2}") == 0);
    CHECK_ERROR(test_structs_nested_Point_write_json(&point, NULL, 0, &len), PP_ERROR_TOO_SHORT);
    CHECK(len == 13);
}

/** A value that can't be encoded can't be written as JSON either. */
static void test_invalid_values(void) {
    uint8_t bad[] = {0xC3};
    pp_string string = {(const char *)bad, 1};
    size_t len;
    char buffer[16];
    CHECK_ERROR(pp_encoded_len(&pp_string_type, &string, &len), PP_ERROR_INVALID_UTF8);
    CHECK_ERROR(
        pp_write_json(&pp_string_type, &string, buffer, sizeof buffer, &len),
        PP_ERROR_INVALID_UTF8
    );
    CHECK(buffer[0] == '\0');
    pp_char c = 0xD800;
    CHECK_ERROR(pp_encoded_len(&pp_char_type, &c, &len), PP_ERROR_INVALID_CHAR);
    pp_string missing = {NULL, 3};
    CHECK_ERROR(pp_encoded_len(&pp_string_type, &missing, &len), PP_ERROR_NULL);
    test_List_u32 list = {NULL, 2};
    CHECK_ERROR(pp_encoded_len(&test_List_u32_type, &list, &len), PP_ERROR_NULL);
}

/** A value that fails to decode is all zeros. */
static void test_failed_decodes(void) {
    pp_arena arena;
    pp_arena_init(&arena);
    test_structs_nested_Point point = {1, 2};
    uint8_t bytes[7] = {0};
    CHECK_ERROR(
        test_structs_nested_Point_decode(bytes, sizeof bytes, &arena, &point),
        PP_ERROR_TOO_SHORT
    );
    CHECK(point.x == 0 && point.y == 0);
    point.x = 1;
    CHECK_ERROR(
        test_structs_nested_Point_read_json("{\"x\":1}", 7, &arena, &point),
        PP_ERROR_JSON_MISSING_FIELD
    );
    CHECK(point.x == 0 && point.y == 0);
    CHECK_ERROR(test_structs_nested_Point_decode(NULL, 1, &arena, &point), PP_ERROR_NULL);
    CHECK_ERROR(test_structs_nested_Point_decode(bytes, 8, NULL, &point), PP_ERROR_NULL);
    pp_arena_free(&arena);
}

/** Each error has its own text. */
static void test_error_texts(void) {
    for (int a = PP_OK; a <= PP_ERROR_JSON_UNKNOWN_NAME; a++) {
        CHECK(pp_error_text((pp_error)a) != NULL);
        for (int b = PP_OK; b < a; b++) {
            CHECK(strcmp(pp_error_text((pp_error)a), pp_error_text((pp_error)b)) != 0);
        }
    }
}

const test_case memory_tests[] = {
    {"buffer_arena", test_buffer_arena},
    {"growing_arena", test_growing_arena},
    {"encode_buffers", test_encode_buffers},
    {"json_buffers", test_json_buffers},
    {"invalid_values", test_invalid_values},
    {"failed_decodes", test_failed_decodes},
    {"error_texts", test_error_texts},
};

const size_t memory_test_count = sizeof memory_tests / sizeof memory_tests[0];
