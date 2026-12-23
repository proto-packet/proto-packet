#include "tests.h"

#include <stdlib.h>

/** The nodes of a list of nodes, each holding the next. */
static test_boxing_Node levels_nodes[PP_MAX_NESTED_LEVELS + 1];

/** Gets a list of `count` nodes, each holding the next. */
static test_boxing_Node *levels_list(size_t count) {
    for (size_t i = 0; i < count; i++) {
        levels_nodes[i].value = (uint32_t)i;
        levels_nodes[i].next = i + 1 < count ? &levels_nodes[i + 1] : NULL;
    }
    return &levels_nodes[0];
}

/** Gets the bytes of a list of `count` nodes, which are 5 bytes each. */
static uint8_t *levels_bytes(size_t count) {
    uint8_t *bytes = support_alloc(5 * count);
    for (size_t i = 0; i < count; i++) {
        bytes[5 * i] = (uint8_t)i;
        bytes[5 * i + 4] = i + 1 < count ? 1 : 0;
    }
    return bytes;
}

/** Gets the JSON of a list of `count` nodes, and its `len`. */
static char *levels_json(size_t count, size_t *len) {
    char *json = support_alloc(32 * count);
    size_t at = 0;
    for (size_t i = 0; i < count; i++) {
        const char *next = i + 1 < count ? ",\"next\":" : "";
        at += (size_t)snprintf(json + at, 32, "{\"value\":%zu%s", i, next);
    }
    for (size_t i = 0; i < count; i++) {
        json[at++] = '}';
    }
    *len = at;
    return json;
}

/** Checks the value of the `count` nodes: as deep as it can be, or 1 level deeper. */
static void levels_check_nodes(size_t count, pp_error expected) {
    test_boxing_Node *node = levels_list(count);
    size_t len;
    CHECK_ERROR(test_boxing_Node_encoded_len(node, &len), expected);
    pp_error short_error = expected == PP_OK ? PP_ERROR_TOO_SHORT : expected;
    CHECK_ERROR(test_boxing_Node_write_json(node, NULL, 0, &len), short_error);
    pp_arena arena;
    pp_arena_init(&arena);
    test_boxing_Node decoded;
    uint8_t *bytes = levels_bytes(count);
    CHECK_ERROR(test_boxing_Node_decode(bytes, 5 * count, &arena, &decoded), expected);
    char *json = levels_json(count, &len);
    CHECK_ERROR(test_boxing_Node_read_json(json, len, &arena, &decoded), expected);
    free(json);
    free(bytes);
    pp_arena_free(&arena);
}

/** A value has at most 64 levels of structs, messages and variants inside each other. */
static void test_nested_levels(void) {
    levels_check_nodes(PP_MAX_NESTED_LEVELS, PP_OK);
    levels_check_nodes(PP_MAX_NESTED_LEVELS + 1, PP_ERROR_NESTED_TOO_DEEP);
}

/** A skipped JSON value is bounded in depth so deeply nested inputs cannot exhaust memory. */
static void test_skipped_depth(void) {
    size_t depth = 128;
    char *json = support_alloc(2 * (depth + 1) + 64);
    size_t at = (size_t)snprintf(json, 64, "{\"x\":1,\"y\":2,\"z\":");
    for (size_t i = 0; i < depth; i++) {
        json[at++] = '[';
    }
    for (size_t i = 0; i < depth; i++) {
        json[at++] = ']';
    }
    json[at++] = '}';
    pp_arena arena;
    pp_arena_init(&arena);
    test_structs_nested_Point point;
    CHECK_OK(test_structs_nested_Point_read_json(json, at, &arena, &point));
    CHECK(point.x == 1 && point.y == 2);
    json[at - 2] = '}';
    CHECK_ERROR(
        test_structs_nested_Point_read_json(json, at, &arena, &point),
        PP_ERROR_JSON_SYNTAX
    );
    at = (size_t)snprintf(json, 64, "{\"x\":1,\"y\":2,\"z\":");
    for (size_t i = 0; i < depth + 1; i++) {
        json[at++] = '[';
    }
    for (size_t i = 0; i < depth + 1; i++) {
        json[at++] = ']';
    }
    json[at++] = '}';
    CHECK_ERROR(
        test_structs_nested_Point_read_json(json, at, &arena, &point),
        PP_ERROR_NESTED_TOO_DEEP
    );
    pp_arena_free(&arena);
    free(json);
}

const test_case level_tests[] = {
    {"nested_levels", test_nested_levels},
    {"skipped_depth", test_skipped_depth},
};

const size_t level_test_count = sizeof level_tests / sizeof level_tests[0];
