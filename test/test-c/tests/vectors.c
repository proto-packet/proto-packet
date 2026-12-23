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

const test_case vector_tests[] = {
    {"encodings", test_encodings},
    {"invalid", test_invalid},
};

const size_t vector_test_count = sizeof vector_tests / sizeof vector_tests[0];
