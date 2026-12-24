/**
 * Checks any bytes as an encoding of each type of the test schema.
 */

#include "fuzz.h"

/** The C layout of a buf. */
typedef struct decode_buf {
    uint8_t *data;
    size_t len;
    size_t capacity;
} decode_buf;

/** Checks that the `value` of the `type` encodes to the `len` `bytes`. */
static void decode_check_encodes(
    const pp_type *type,
    const void *value,
    const uint8_t *bytes,
    size_t len
) {
    pp_arena arena;
    pp_arena_init(&arena);
    pp_bytes encoded = {NULL, 0};
    if (CHECK_OK(pp_encode_arena(type, value, &arena, &encoded))) {
        CHECK(encoded.len == len && (len == 0 || memcmp(encoded.data, bytes, len) == 0));
    }
    pp_arena_free(&arena);
}

/**
 * Checks the `len` `bytes` as an encoding of the `type`.
 *
 * - A ref and a buf accept the bytes when decoding does, and fail with the same error otherwise.
 * - Bytes that decode are the one encoding of their value, so the value encodes back to them.
 * - The ref, the bufs and the mut of bytes that decode agree with the value.
 * - A message is the one without a field after the field is removed by its tag.
 */
static void decode_check(const pp_type *type, const uint8_t *bytes, size_t len) {
    pp_arena arena;
    pp_arena_init(&arena);
    void *value = support_alloc(type->size);
    pp_error error = pp_decode(type, bytes, len, &arena, value);
    pp_bytes ref = {NULL, 0};
    decode_buf buf = {NULL, 0, 0};
    CHECK_ERROR(pp_validate(type, bytes, len), error);
    CHECK_ERROR(pp_ref_new(type, bytes, len, &ref), error);
    CHECK_ERROR(pp_buf_new(type, bytes, len, &buf), error);
    pp_buf_free(&buf);
    if (error == PP_OK) {
        decode_check_encodes(type, value, bytes, len);
        support_check_forms(type, bytes, len, value);
    }
    free(value);
    pp_arena_free(&arena);
}

int LLVMFuzzerTestOneInput(const uint8_t *data, size_t size) {
    for (size_t i = 0; i < test_packet_type_count; i++) {
        decode_check(test_packet_types[i], data, size);
        fuzz_stop_on_failure(test_packet_types[i]);
    }
    return 0;
}
