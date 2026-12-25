/**
 * Checks any bytes as the JSON of a type of the test schema.
 *
 * The input is the number of the type in two bytes, which is its place in `test_packet_types`, then
 * the JSON.
 */

#include "fuzz.h"

/** Checks that the `value` of the `type` writes the `json`. */
static void json_check_writes(const pp_type *type, const void *value, pp_string json) {
    pp_arena arena;
    pp_arena_init(&arena);
    pp_string written = {NULL, 0};
    if (CHECK_OK(pp_write_json_arena(type, value, &arena, &written))) {
        if (!CHECK(written.len == json.len && memcmp(written.data, json.data, json.len) == 0)) {
            (void)fprintf(stderr, "  expected: %s\n  written:  %s\n", json.data, written.data);
        }
    }
    pp_arena_free(&arena);
}

/**
 * Checks the `len` bytes of the `text` as the JSON of the `type`.
 *
 * - A value that is read writes JSON that reads back to a value that writes the same JSON.
 * - A value that is read and can be encoded decodes back to a value that writes the same JSON.
 */
static void json_check(const pp_type *type, const char *text, size_t len) {
    pp_arena arena;
    pp_arena_init(&arena);
    void *value = support_alloc(type->size);
    void *read = support_alloc(type->size);
    pp_string json = {NULL, 0};
    pp_bytes encoded = {NULL, 0};
    if (pp_read_json(type, text, len, &arena, value) == PP_OK &&
        CHECK_OK(pp_write_json_arena(type, value, &arena, &json))) {
        if (CHECK_OK(pp_read_json(type, json.data, json.len, &arena, read))) {
            json_check_writes(type, read, json);
        }
        if (pp_encode_arena(type, value, &arena, &encoded) == PP_OK &&
            CHECK_OK(pp_decode(type, encoded.data, encoded.len, &arena, read))) {
            json_check_writes(type, read, json);
        }
    }
    free(read);
    free(value);
    pp_arena_free(&arena);
}

int LLVMFuzzerTestOneInput(const uint8_t *data, size_t size) {
    if (size < 2) {
        return 0;
    }
    size_t number = (size_t)data[0] << 8 | data[1];
    const pp_type *type = test_packet_types[number % test_packet_type_count];
    json_check(type, (const char *)data + 2, size - 2);
    fuzz_stop_on_failure(type);
    return 0;
}
