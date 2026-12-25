#include <stdlib.h>

#include "tests.h"

/** The most bytes of a line of the vectors. */
#define VECTORS_MAX_LINE 65536

/** Checks each test vector: its bytes, its JSON and that its bytes are the one encoding. */
static void test_encodings(void) {
    FILE *file = fopen(PACKET_VECTORS, "r");
    if (!CHECK(file != NULL)) {
        return;
    }
    static char line[VECTORS_MAX_LINE];
    size_t count = 0;
    while (fgets(line, VECTORS_MAX_LINE, file) != NULL) {
        CHECK(strchr(line, '\n') != NULL);
        char *type_start = support_find_string(line, "type");
        char *json_start = support_find_string(line, "json");
        char *hex_start = support_find_string(line, "hex");
        const char *type_name = support_unescape(type_start);
        const char *json = support_unescape(json_start);
        const char *hex = support_unescape(hex_start);
        if (!CHECK(type_name != NULL && json != NULL && hex != NULL)) {
            continue;
        }
        const pp_type *type = support_type_named(type_name);
        if (!CHECK(type != NULL)) {
            (void)fprintf(stderr, "  no type: %s\n", type_name);
            continue;
        }
        support_check_encodings(type, NULL, hex, json);
        count++;
    }
    CHECK(count > 0);
    (void)printf("  %zu vectors, %zu changes\n", count, support_change_count());
    (void)fclose(file);
}

/** Gets the error of the Rust runtime's `name` of it, or `PP_OK` when it isn't one. */
static pp_error error_named(const char *name) {
    static const struct {
        const char *name;
        pp_error error;
    } errors[] = {
        {"InvalidFloat", PP_ERROR_INVALID_FLOAT},
        {"InvalidFixed", PP_ERROR_INVALID_FIXED},
        {"InvalidBigInt", PP_ERROR_INVALID_BIG_INT},
    };

    for (size_t i = 0; i < sizeof errors / sizeof errors[0]; i++) {
        if (strcmp(errors[i].name, name) == 0) {
            return errors[i].error;
        }
    }
    return PP_OK;
}

/** Checks that each invalid vector fails to decode with its error. */
static void test_invalid(void) {
    FILE *file = fopen(PACKET_INVALID_VECTORS, "r");
    if (!CHECK(file != NULL)) {
        return;
    }
    static char line[VECTORS_MAX_LINE];
    size_t count = 0;
    while (fgets(line, VECTORS_MAX_LINE, file) != NULL) {
        char *type_start = support_find_string(line, "type");
        char *hex_start = support_find_string(line, "hex");
        char *error_start = support_find_string(line, "error");
        const char *type_name = support_unescape(type_start);
        const char *hex = support_unescape(hex_start);
        const char *error_name = support_unescape(error_start);
        if (!CHECK(type_name != NULL && hex != NULL && error_name != NULL)) {
            continue;
        }
        const pp_type *type = support_type_named(type_name);
        pp_error error = error_named(error_name);
        if (!CHECK(type != NULL && error != PP_OK)) {
            (void)fprintf(stderr, "  no type or error: %s %s\n", type_name, error_name);
            continue;
        }
        support_check_decode_error(type, hex, error);
        count++;
    }
    CHECK(count > 0);
    (void)printf("  %zu invalid vectors\n", count);
    (void)fclose(file);
}

/** Checks that the `json` of the `type` reads to the bytes of the `hex`, or isn't read without it. */
static void check_json_vector(const pp_type *type, const char *json, const char *hex) {
    pp_arena arena;
    pp_arena_init(&arena);
    void *value = support_alloc(type->size);
    pp_error error = pp_read_json(type, json, strlen(json), &arena, value);
    if (hex == NULL) {
        CHECK(error != PP_OK);
    } else if (CHECK_OK(error)) {
        size_t len = strlen(hex) / 2;
        uint8_t *bytes = support_alloc(len + 1);
        CHECK(support_from_hex(hex, bytes, len) == len);
        support_check_bytes(type, value, bytes, len);
        free(bytes);
    }
    free(value);
    pp_arena_free(&arena);
}

/** Checks that the value of the `type` of the `hex` is too large for JSON. */
static void check_no_json(const pp_type *type, const char *hex) {
    pp_arena arena;
    pp_arena_init(&arena);
    void *value = support_alloc(type->size);
    size_t len = strlen(hex) / 2;
    uint8_t *bytes = support_alloc(len + 1);
    CHECK(support_from_hex(hex, bytes, len) == len);
    if (CHECK_OK(pp_decode(type, bytes, len, &arena, value))) {
        pp_string json;
        CHECK_ERROR(pp_write_json_arena(type, value, &arena, &json), PP_ERROR_TOO_LARGE);
    }
    free(bytes);
    free(value);
    pp_arena_free(&arena);
}

/**
 * Checks that the text of each JSON vector reads to its bytes, or isn't read.
 *
 * - A vector without a text has the bytes of a value that has no JSON.
 */
static void test_json_vectors(void) {
    FILE *file = fopen(PACKET_JSON_VECTORS, "r");
    if (!CHECK(file != NULL)) {
        return;
    }
    static char line[VECTORS_MAX_LINE];
    size_t count = 0;
    while (fgets(line, VECTORS_MAX_LINE, file) != NULL) {
        char *type_start = support_find_string(line, "type");
        char *json_start = support_find_string(line, "json");
        char *hex_start = support_find_string(line, "hex");
        const char *type_name = support_unescape(type_start);
        const char *json = support_unescape(json_start);
        const char *hex = support_unescape(hex_start);
        const pp_type *type = type_name == NULL ? NULL : support_type_named(type_name);
        if (!CHECK(type != NULL && (json != NULL || hex != NULL))) {
            continue;
        }
        int failures = support_failures();
        if (json == NULL) {
            check_no_json(type, hex);
        } else {
            check_json_vector(type, json, hex);
        }
        if (support_failures() != failures) {
            (void)fprintf(stderr, "  %s %s\n", type_name, json == NULL ? hex : json);
        }
        count++;
    }
    CHECK(count > 0);
    (void)printf("  %zu JSON vectors\n", count);
    (void)fclose(file);
}

const test_case vector_tests[] = {
    {"encodings", test_encodings},
    {"invalid", test_invalid},
    {"json_vectors", test_json_vectors},
};

const size_t vector_test_count = sizeof vector_tests / sizeof vector_tests[0];
