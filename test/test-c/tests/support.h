/**
 * The checks and the helpers of the tests.
 */

#ifndef SUPPORT_H
#define SUPPORT_H

#include "test.h"

#include <stdio.h>
#include <string.h>

/** A test: a function of checks with its name. */
typedef struct test_case {
    const char *name;
    void (*run)(void);
} test_case;

/** Runs the `count` tests of the `group`, and counts the ones that fail. */
void support_run(const char *group, const test_case *tests, size_t count);

/** Gets the number of failed checks. */
int support_failures(void);

/** Records a failed check of the `text` at the `file` and `line`. */
void support_fail(const char *text, const char *file, int line);

/** Records a check that the `actual` error is the `expected` one. */
bool support_check_error(
    pp_error actual,
    pp_error expected,
    const char *text,
    const char *file,
    int line
);

/** Checks the `condition`, and gets it. */
#define CHECK(condition)                                                                           \
    ((condition) ? true : (support_fail(#condition, __FILE__, __LINE__), false))

/** Checks that the `call` returns the `expected` error. */
#define CHECK_ERROR(call, expected)                                                                \
    support_check_error((call), (expected), #call, __FILE__, __LINE__)

/** Checks that the `call` succeeds. */
#define CHECK_OK(call) CHECK_ERROR(call, PP_OK)

/** Gets `size` bytes of zeros from the heap, and stops the tests when there are none. */
void *support_alloc(size_t size);

/** Gets the type of the test schema with the schema `name`, or `NULL`. */
const pp_type *support_type_named(const char *name);

/** Decodes the `hex` to the `bytes` of the `capacity`, and gets their number. */
size_t support_from_hex(const char *hex, uint8_t *bytes, size_t capacity);

/** Writes the hex of the `len` `bytes` to the `hex`, which has room for it and a 0 byte. */
void support_to_hex(const uint8_t *bytes, size_t len, char *hex);

/** Finds the string value of the `key` in the JSON object of the `line`, or `NULL`. */
char *support_find_string(char *line, const char *key);

/**
 * Unescapes the JSON string that starts at the `in`, in place, and gets its text.
 *
 * The quote that ends it becomes a 0 byte.
 */
const char *support_unescape(char *in);

/** Checks that the `value` of the `type` encodes to the `len` `bytes`. */
void support_check_bytes(const pp_type *type, const void *value, const uint8_t *bytes, size_t len);

/** Encodes the message of the `count` raw `fields`, in tag order, to new bytes of the `arena`. */
pp_bytes support_message(const pp_unknown_field *fields, size_t count, pp_arena *arena);

/**
 * Checks the encodings of the `value` of the `type`: its `hex` and its `json`.
 *
 * - The value encodes to the hex, and writes the JSON.
 * - The hex decodes, and the JSON reads, to a value that is the same.
 * - Every change to the bytes is rejected, or is the one encoding of another value.
 */
void support_check_encodings(
    const pp_type *type,
    const void *value,
    const char *hex,
    const char *json
);

/**
 * Checks that every change to the `len` `bytes` of the `type` fails or encodes to itself.
 *
 * - A ref accepts a change when decoding does, and fails with the same error otherwise.
 * - The views of a change that is accepted are the views of the value it decodes to.
 */
void support_check_one_encoding(const pp_type *type, const uint8_t *bytes, size_t len);

/** Gets the number of changes to bytes that were checked. */
size_t support_change_count(void);

/**
 * Checks the forms of the `len` `bytes` of a struct, a message or a variant of the `type`.
 *
 * - The ref of the bytes has the views of the parts of the C `value`, deeply.
 * - A buf of the bytes, of the value and of the ref has the bytes, and so does a mut of a struct.
 * - Each form decodes to the value, and encodes to the bytes, writing each byte of them.
 * - A message gets and removes each of its fields by its tag, in its C value and in a buf.
 */
void support_check_forms(const pp_type *type, const uint8_t *bytes, size_t len, const void *value);

/**
 * Checks the setters of the `first` bytes of the `type` with the parts of the `second`.
 *
 * - A field, a case, an element or an entry of the second is set in the first.
 * - An element or an entry of the first is removed.
 * - The bytes are then the encoding of the first value with that change.
 */
void support_check_setters(const pp_type *type, pp_bytes first, pp_bytes second);

/**
 * Checks that the field with the `tag` is removed from the message `bytes` when it `is_present`.
 *
 * - The C value and a buf of the `bytes` are the `expected` bytes after it is removed.
 * - Removing it again changes nothing.
 */
void support_check_remove(
    const pp_type *type,
    pp_bytes bytes,
    uint16_t tag,
    bool is_present,
    pp_bytes expected
);

/** Checks that the message `bytes` without its unknown fields are the `expected` bytes. */
void support_check_remove_unknown(const pp_type *type, pp_bytes bytes, pp_bytes expected);

/**
 * Checks that the `len` encoded bytes at the `data` are copied as the `size` `bytes`.
 *
 * - Every byte of them is written, and no byte after them.
 * - A target too short for them is left as it was.
 */
void support_check_written(const uint8_t *data, size_t len, const uint8_t *bytes, size_t size);

/** Checks that the `json` reads to a value of the `type` that writes the `expected` JSON. */
void support_check_json(const pp_type *type, const char *json, const char *expected);

/** Checks that reading the `json` as the `type` fails with the `error`. */
void support_check_json_error(const pp_type *type, const char *json, pp_error error);

/** Checks that decoding the `hex` as the `type` fails with the `error`. */
void support_check_decode_error(const pp_type *type, const char *hex, pp_error error);

/** Creates a string from the `text`. */
pp_string support_string(const char *text);

#endif
