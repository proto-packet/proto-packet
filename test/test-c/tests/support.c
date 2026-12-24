#include "support.h"

#include <stdlib.h>

/** The most bytes of an encoding in a check. */
#define SUPPORT_MAX_BYTES 65536

/** The name of the test that runs. */
static const char *support_test = "";

/** The checks that failed. */
static int support_failed = 0;

void support_run(const char *group, const test_case *tests, size_t count) {
    for (size_t i = 0; i < count; i++) {
        int before = support_failed;
        support_test = tests[i].name;
        tests[i].run();
        const char *result = support_failed == before ? "ok  " : "FAIL";
        (void)printf("%s %s.%s\n", result, group, tests[i].name);
    }
}

int support_failures(void) {
    return support_failed;
}

void *support_alloc(size_t size) {
    void *memory = calloc(1, size);
    if (memory == NULL) {
        (void)fprintf(stderr, "out of memory\n");
        abort();
    }
    return memory;
}

void support_fail(const char *text, const char *file, int line) {
    support_failed++;
    (void)fprintf(stderr, "%s:%d: %s: failed: %s\n", file, line, support_test, text);
}

bool support_check_error(
    pp_error actual,
    pp_error expected,
    const char *text,
    const char *file,
    int line
) {
    if (actual != expected) {
        support_failed++;
        (void)fprintf(
            stderr,
            "%s:%d: %s: %s: expected %s, got %s\n",
            file,
            line,
            support_test,
            text,
            pp_error_text(expected),
            pp_error_text(actual)
        );
    }
    return actual == expected;
}

const pp_type *support_type_named(const char *name) {
    for (size_t i = 0; i < test_packet_type_count; i++) {
        if (strcmp(test_packet_types[i]->name, name) == 0) {
            return test_packet_types[i];
        }
    }
    return NULL;
}

/** Gets the value of the hex digit `c`. */
static uint8_t support_hex_digit(char c) {
    return (uint8_t)(c <= '9' ? c - '0' : c - 'a' + 10);
}

size_t support_from_hex(const char *hex, uint8_t *bytes, size_t capacity) {
    size_t len = strlen(hex) / 2;
    for (size_t i = 0; i < len && i < capacity; i++) {
        bytes[i] =
            (uint8_t)(support_hex_digit(hex[2 * i]) << 4 | support_hex_digit(hex[2 * i + 1]));
    }
    return len;
}

void support_to_hex(const uint8_t *bytes, size_t len, char *hex) {
    static const char digits[] = "0123456789abcdef";
    for (size_t i = 0; i < len; i++) {
        hex[2 * i] = digits[bytes[i] >> 4];
        hex[2 * i + 1] = digits[bytes[i] & 0xF];
    }
    hex[2 * len] = '\0';
}

/** Gets the value of the 4 hex digits at the `p`. */
static unsigned support_hex4(const char *p) {
    unsigned value = 0;
    for (int i = 0; i < 4; i++) {
        char c = p[i];
        unsigned digit = (unsigned)(c <= '9' ? c - '0' : (c | 0x20) - 'a' + 10);
        value = value * 16 + digit;
    }
    return value;
}

/** Writes the UTF-8 of the character `c` at the `out`, and gets the end. */
static char *support_put_utf8(unsigned c, char *out) {
    if (c < 0x80) {
        *out++ = (char)c;
    } else if (c < 0x800) {
        *out++ = (char)(0xC0 | (c >> 6));
        *out++ = (char)(0x80 | (c & 0x3F));
    } else if (c < 0x10000) {
        *out++ = (char)(0xE0 | (c >> 12));
        *out++ = (char)(0x80 | ((c >> 6) & 0x3F));
        *out++ = (char)(0x80 | (c & 0x3F));
    } else {
        *out++ = (char)(0xF0 | (c >> 18));
        *out++ = (char)(0x80 | ((c >> 12) & 0x3F));
        *out++ = (char)(0x80 | ((c >> 6) & 0x3F));
        *out++ = (char)(0x80 | (c & 0x3F));
    }
    return out;
}

char *support_find_string(char *line, const char *key) {
    char pattern[32];
    (void)snprintf(pattern, sizeof pattern, "\"%s\":\"", key);
    char *start = strstr(line, pattern);
    return start == NULL ? NULL : start + strlen(pattern);
}

const char *support_unescape(char *in) {
    if (in == NULL) {
        return NULL;
    }
    char *out = in;
    const char *text = in;
    while (*in != '"') {
        if (*in != '\\') {
            *out++ = *in++;
            continue;
        }
        char escape = in[1];
        in += 2;
        if (escape == 'u') {
            unsigned c = support_hex4(in);
            in += 4;
            if (c >= 0xD800 && c < 0xDC00) {
                c = 0x10000 + ((c - 0xD800) << 10) + (support_hex4(in + 2) - 0xDC00);
                in += 6;
            }
            out = support_put_utf8(c, out);
            continue;
        }
        const char *escapes = "bfnrt";
        const char *values = "\b\f\n\r\t";
        const char *found = strchr(escapes, escape);
        if (found != NULL) {
            escape = values[found - escapes];
        }
        *out++ = escape;
    }
    *in = '\0';
    *out = '\0';
    return text;
}

void support_check_bytes(const pp_type *type, const void *value, const uint8_t *bytes, size_t len) {
    pp_arena arena;
    pp_arena_init(&arena);
    pp_bytes encoded = {NULL, 0};
    if (CHECK_OK(pp_encode_arena(type, value, &arena, &encoded))) {
        bool is_same = encoded.len == len && (len == 0 || memcmp(encoded.data, bytes, len) == 0);
        if (!CHECK(is_same)) {
            char *expected = support_alloc(2 * len + 1);
            char *actual = support_alloc(2 * encoded.len + 1);
            support_to_hex(bytes, len, expected);
            support_to_hex(encoded.data, encoded.len, actual);
            (void)fprintf(
                stderr,
                "  %s\n  expected: %s\n  encoded:  %s\n",
                type->name,
                expected,
                actual
            );
            free(actual);
            free(expected);
        }
    }
    pp_arena_free(&arena);
}

pp_bytes support_message(const pp_unknown_field *fields, size_t count, pp_arena *arena) {
    pp_bytes message = {NULL, 0};
    if (count == 0) {
        return message;
    }
    uint64_t bits = 0;
    uint16_t high_count = 0;
    size_t len = 10 + 4 * (count - 1);
    for (size_t i = 0; i < count; i++) {
        if (fields[i].tag <= 64) {
            bits |= (uint64_t)1 << (fields[i].tag - 1);
        } else {
            high_count++;
            len += 2;
        }
        len += fields[i].value.len;
    }
    uint8_t *bytes = pp_arena_alloc(arena, len, 1);
    if (!CHECK(bytes != NULL)) {
        return message;
    }
    uint8_t *p = pp_put_u64(pp_put_u16(bytes, high_count), bits);
    for (size_t i = count - high_count; i < count; i++) {
        p = pp_put_u16(p, fields[i].tag);
    }
    uint32_t end = (uint32_t)(4 * (count - 1));
    for (size_t i = 0; i + 1 < count; i++) {
        end += (uint32_t)fields[i].value.len;
        p = pp_put_u32(p, end);
    }
    for (size_t i = 0; i < count; i++) {
        if (fields[i].value.len > 0) {
            memcpy(p, fields[i].value.data, fields[i].value.len);
            p += fields[i].value.len;
        }
    }
    CHECK(p == bytes + len);
    message.data = bytes;
    message.len = len;
    return message;
}

/** Checks that the `value` writes the `json`. */
static void support_check_writes(const pp_type *type, const void *value, const char *json) {
    pp_arena arena;
    pp_arena_init(&arena);
    pp_string written = {NULL, 0};
    if (CHECK_OK(pp_write_json_arena(type, value, &arena, &written))) {
        if (!CHECK(written.len == strlen(json) && memcmp(written.data, json, written.len) == 0)) {
            (void)fprintf(
                stderr,
                "  %s expected: %s\n  %s written:  %s\n",
                type->name,
                json,
                type->name,
                written.data
            );
        }
    }
    pp_arena_free(&arena);
}

/** Checks that the values `a` and `b` of the `type` are the same. */
static void support_check_same(const pp_type *type, const void *a, const void *b) {
    int order = 1;
    CHECK_OK(pp_compare(type, a, b, &order));
    CHECK(order == 0);
}

void support_check_encodings(
    const pp_type *type,
    const void *value,
    const char *hex,
    const char *json
) {
    uint8_t *bytes = support_alloc(strlen(hex) / 2 + 1);
    size_t len = support_from_hex(hex, bytes, strlen(hex) / 2);
    if (value != NULL) {
        support_check_bytes(type, value, bytes, len);
        support_check_writes(type, value, json);
    }
    pp_arena arena;
    pp_arena_init(&arena);
    void *decoded = support_alloc(type->size);
    void *read = support_alloc(type->size);
    if (CHECK_OK(pp_decode(type, bytes, len, &arena, decoded))) {
        support_check_bytes(type, decoded, bytes, len);
        support_check_writes(type, decoded, json);
        support_check_forms(type, bytes, len, decoded);
        if (value != NULL) {
            support_check_same(type, value, decoded);
        }
    }
    if (CHECK_OK(pp_read_json(type, json, strlen(json), &arena, read))) {
        support_check_bytes(type, read, bytes, len);
        support_check_writes(type, read, json);
        support_check_same(type, decoded, read);
    }
    support_check_one_encoding(type, bytes, len);
    free(read);
    free(decoded);
    pp_arena_free(&arena);
    free(bytes);
}

/** The number of changes to bytes that were checked. */
static size_t support_changes = 0;

size_t support_change_count(void) {
    return support_changes;
}

/**
 * Checks that the `len` `changed` bytes fail to decode, or encode to themselves.
 *
 * A ref and a buf are made of them only when they decode, and otherwise fail with the same error.
 */
static void support_check_change(
    const pp_type *type,
    const uint8_t *changed,
    size_t len,
    void *value,
    pp_arena *arena
) {
    pp_error error = pp_decode(type, changed, len, arena, value);
    pp_bytes ref = {NULL, 0};

    struct {
        uint8_t *data;
        size_t len;
        size_t capacity;
    } buf = {NULL, 0, 0};

    bool is_same = CHECK_ERROR(pp_ref_new(type, changed, len, &ref), error);
    is_same = CHECK_ERROR(pp_buf_new(type, changed, len, &buf), error) && is_same;
    if (!is_same) {
        (void)fprintf(stderr, "  %s: a change of %zu bytes\n", type->name, len);
    }
    pp_buf_free(&buf);
    if (error == PP_OK) {
        support_check_bytes(type, value, changed, len);
        support_check_forms(type, changed, len, value);
    }
    support_changes++;
    pp_arena_free(arena);
}

void support_check_one_encoding(const pp_type *type, const uint8_t *bytes, size_t len) {
    pp_arena arena;
    pp_arena_init(&arena);
    void *value = support_alloc(type->size);
    uint8_t *changed = support_alloc(len + 1);
    memcpy(changed, bytes, len);
    for (size_t offset = 0; offset < len; offset++) {
        for (int bit = 0; bit < 8; bit++) {
            changed[offset] ^= (uint8_t)(1U << bit);
            support_check_change(type, changed, len, value, &arena);
            changed[offset] ^= (uint8_t)(1U << bit);
        }
        support_check_change(type, changed, offset, value, &arena);
    }
    changed[len] = 0;
    support_check_change(type, changed, len + 1, value, &arena);
    free(changed);
    free(value);
}

void support_check_json(const pp_type *type, const char *json, const char *expected) {
    pp_arena arena;
    pp_arena_init(&arena);
    void *value = support_alloc(type->size);
    if (CHECK_OK(pp_read_json(type, json, strlen(json), &arena, value))) {
        support_check_writes(type, value, expected);
    }
    free(value);
    pp_arena_free(&arena);
}

void support_check_json_error(const pp_type *type, const char *json, pp_error error) {
    pp_arena arena;
    pp_arena_init(&arena);
    void *value = support_alloc(type->size);
    if (!CHECK_ERROR(pp_read_json(type, json, strlen(json), &arena, value), error)) {
        (void)fprintf(stderr, "  %s: %s\n", type->name, json);
    }
    free(value);
    pp_arena_free(&arena);
}

void support_check_decode_error(const pp_type *type, const char *hex, pp_error error) {
    uint8_t bytes[SUPPORT_MAX_BYTES];
    size_t len = support_from_hex(hex, bytes, sizeof bytes);
    pp_arena arena;
    pp_arena_init(&arena);
    void *value = support_alloc(type->size);
    if (!CHECK_ERROR(pp_decode(type, bytes, len, &arena, value), error)) {
        (void)fprintf(stderr, "  %s: %s\n", type->name, hex);
    }
    free(value);
    pp_arena_free(&arena);
}

pp_string support_string(const char *text) {
    pp_string string = {text, strlen(text)};
    return string;
}
