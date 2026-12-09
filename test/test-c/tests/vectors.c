#include "tests.h"

/** The most bytes of a line of the vectors. */
#define VECTORS_MAX_LINE 65536

/** Checks each test vector: its bytes, its JSON & that its bytes are the one encoding. */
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

const test_case vector_tests[] = {
    {"encodings", test_encodings},
};

const size_t vector_test_count = sizeof vector_tests / sizeof vector_tests[0];
