#include "tests.h"

/** The most bytes of a line of the vectors. */
#define VECTORS_MAX_LINE 65536

/** Gets the value of the 4 hex digits at the `p`. */
static unsigned vectors_hex4(const char *p) {
    unsigned value = 0;
    for (int i = 0; i < 4; i++) {
        char c = p[i];
        unsigned digit = (unsigned)(c <= '9' ? c - '0' : (c | 0x20) - 'a' + 10);
        value = value * 16 + digit;
    }
    return value;
}

/** Writes the UTF-8 of the character `c` at the `out`, & gets the end. */
static char *vectors_put_utf8(unsigned c, char *out) {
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

/** Finds the string value of the `key` in the JSON object of the `line`, or `NULL`. */
static char *vectors_find(char *line, const char *key) {
    char pattern[32];
    (void)snprintf(pattern, sizeof pattern, "\"%s\":\"", key);
    char *start = strstr(line, pattern);
    return start == NULL ? NULL : start + strlen(pattern);
}

/**
 * Unescapes the JSON string that starts at the `in`, in place, & gets its text.
 *
 * The quote that ends it becomes a 0 byte.
 */
static const char *vectors_unescape(char *in) {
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
            unsigned c = vectors_hex4(in);
            in += 4;
            if (c >= 0xD800 && c < 0xDC00) {
                c = 0x10000 + ((c - 0xD800) << 10) + (vectors_hex4(in + 2) - 0xDC00);
                in += 6;
            }
            out = vectors_put_utf8(c, out);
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
        char *type_start = vectors_find(line, "type");
        char *json_start = vectors_find(line, "json");
        char *hex_start = vectors_find(line, "hex");
        const char *type_name = vectors_unescape(type_start);
        const char *json = vectors_unescape(json_start);
        const char *hex = vectors_unescape(hex_start);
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
    (void)fclose(file);
}

const test_case vector_tests[] = {
    {"encodings", test_encodings},
};

const size_t vector_test_count = sizeof vector_tests / sizeof vector_tests[0];
