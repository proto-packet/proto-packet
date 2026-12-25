#include "pp_json.h"

#include <math.h>
#include <stdlib.h>

/**
 * The arrays and objects that can be read inside each other, plus 1.
 *
 * - This is serde_json's limit, so the same JSON is too deep for both runtimes.
 * - A skipped value, such as the value of a field the reader doesn't know, has no limit.
 */
#define PP_JSON_DEPTH 128

/** A reader of JSON. */
typedef struct pp_json_reader {
    const char *p;
    const char *end;
    pp_arena *arena;
    int depth;
    char *scratch;
    size_t scratch_capacity;
} pp_json_reader;

/** A JSON number, as serde_json sorts it: an unsigned, a negative or a float. */
typedef struct pp_json_number {
    enum {
        PP_NUMBER_U64,
        PP_NUMBER_I64,
        PP_NUMBER_F64
    } kind;

    uint64_t u64;
    int64_t i64;
    const char *text;
    size_t len;
} pp_json_number;

/** A growing buffer of the elements of a list, a set or a map, while they are read. */
typedef struct pp_json_elements {
    uint8_t *data;
    size_t count;
    size_t capacity;
    size_t stride;
} pp_json_elements;

static pp_error pp_read_value(pp_json_reader *r, const pp_type *type, int levels, void *out);

/* Tokens */

static char pp_peek(pp_json_reader *r) {
    while (r->p < r->end && (*r->p == ' ' || *r->p == '\n' || *r->p == '\t' || *r->p == '\r')) {
        r->p++;
    }
    if (r->p == r->end) {
        return '\0';
    }
    return *r->p;
}

static bool pp_eat(pp_json_reader *r, char c) {
    if (pp_peek(r) != c) {
        return false;
    }
    r->p++;
    return true;
}

static pp_error pp_eat_literal(pp_json_reader *r, const char *literal, size_t len) {
    pp_peek(r);
    if ((size_t)(r->end - r->p) < len || memcmp(r->p, literal, len) != 0) {
        return PP_ERROR_JSON_SYNTAX;
    }
    r->p += len;
    return PP_OK;
}

/** Gets the error of a value that isn't of the type being read: a JSON error unless it's JSON. */
static pp_error pp_wrong_type(pp_json_reader *r) {
    char c = pp_peek(r);
    bool is_value = c == '"' || c == '-' || (c >= '0' && c <= '9') || c == 't' || c == 'f' ||
        c == 'n' || c == '[' || c == '{';
    return is_value ? PP_ERROR_JSON_VALUE : PP_ERROR_JSON_SYNTAX;
}

/** Enters the array or the object that starts with the `open` character. */
static pp_error pp_enter(pp_json_reader *r, char open) {
    if (!pp_eat(r, open)) {
        return pp_wrong_type(r);
    }
    return --r->depth == 0 ? PP_ERROR_NESTED_TOO_DEEP : PP_OK;
}

/**
 * Moves to the next item of an array or an object that ends with the `close` character.
 *
 * Sets `has` when there is one, after the `,` that follows the item before it.
 */
static pp_error pp_next_item(pp_json_reader *r, char close, bool *first, bool *has) {
    char c = pp_peek(r);
    *has = false;
    if (c == close) {
        r->p++;
        r->depth++;
        return PP_OK;
    }
    if (!*first) {
        if (c != ',') {
            return PP_ERROR_JSON_SYNTAX;
        }
        r->p++;
    }
    *first = false;
    *has = true;
    return PP_OK;
}

/** Checks that the array has no more items, so it is of the `count` it has. */
static pp_error pp_end_array(pp_json_reader *r, bool *first) {
    bool has;
    pp_error error = pp_next_item(r, ']', first, &has);
    if (error != PP_OK) {
        return error;
    }
    return has ? PP_ERROR_JSON_VALUE : PP_OK;
}

/* Strings */

/** Gets the value of the hex digit `c`, or -1. */
static int pp_hex_digit(char c) {
    if (c >= '0' && c <= '9') {
        return c - '0';
    }
    if (c >= 'a' && c <= 'f') {
        return c - 'a' + 10;
    }
    if (c >= 'A' && c <= 'F') {
        return c - 'A' + 10;
    }
    return -1;
}

/** Gets the value of the 4 hex digits at the `p`, or -1. */
static long pp_hex4(const char *p) {
    long value = 0;
    for (int i = 0; i < 4; i++) {
        int digit = pp_hex_digit(p[i]);
        if (digit < 0) {
            return -1;
        }
        value = value * 16 + digit;
    }
    return value;
}

/**
 * Scans the `\u` escape at the `p` and the one after it for a surrogate pair, and gets the
 * character.
 *
 * - When `is_strict`, a surrogate that isn't in a pair is an error, as it is in a string value.
 * - Otherwise it is its own character, as it is in a value serde_json skips.
 */
static long pp_scan_unicode(const char **p, const char *end, bool is_strict) {
    if (end - *p < 6) {
        return -1;
    }
    long c = pp_hex4(*p + 2);
    *p += 6;
    if (c < 0 || !is_strict || c < 0xD800 || c > 0xDFFF) {
        return c;
    }
    if (c >= 0xDC00 || end - *p < 6 || (*p)[0] != '\\' || (*p)[1] != 'u') {
        return -1;
    }
    long low = pp_hex4(*p + 2);
    if (low < 0xDC00 || low > 0xDFFF) {
        return -1;
    }
    *p += 6;
    return 0x10000 + ((c - 0xD800) << 10) + (low - 0xDC00);
}

/** Writes the UTF-8 bytes of the character `c` at the `out`, and gets their number. */
static size_t pp_put_utf8(long c, char *out) {
    if (c < 0x80) {
        out[0] = (char)c;
        return 1;
    }
    if (c < 0x800) {
        out[0] = (char)(0xC0 | (c >> 6));
        out[1] = (char)(0x80 | (c & 0x3F));
        return 2;
    }
    if (c < 0x10000) {
        out[0] = (char)(0xE0 | (c >> 12));
        out[1] = (char)(0x80 | ((c >> 6) & 0x3F));
        out[2] = (char)(0x80 | (c & 0x3F));
        return 3;
    }
    out[0] = (char)(0xF0 | (c >> 18));
    out[1] = (char)(0x80 | ((c >> 12) & 0x3F));
    out[2] = (char)(0x80 | ((c >> 6) & 0x3F));
    out[3] = (char)(0x80 | (c & 0x3F));
    return 4;
}

/**
 * Reads the JSON string at the reader, and writes its text to the `out` when it isn't `NULL`.
 *
 * - The `out` has room for the raw text, which is never shorter than the text.
 * - The `len` is the length of the raw text, or of the text when it is written.
 */
static pp_error pp_scan_string(pp_json_reader *r, bool is_strict, char *out, size_t *len) {
    *len = 0;
    if (!pp_eat(r, '"')) {
        return pp_wrong_type(r);
    }
    const char *start = r->p;
    size_t written = 0;
    while (r->p < r->end && *r->p != '"') {
        const char *from = r->p;
        long c = (uint8_t)*r->p;
        if (c < 0x20) {
            return PP_ERROR_JSON_SYNTAX;
        }
        if (c != '\\') {
            r->p++;
        } else if (r->end - r->p >= 2 && r->p[1] == 'u') {
            c = pp_scan_unicode(&r->p, r->end, is_strict);
        } else {
            const char *escapes = "\"\\/bfnrt";
            const char *values = "\"\\/\b\f\n\r\t";
            const char *found = r->end - r->p >= 2 ? strchr(escapes, r->p[1]) : NULL;
            if (found == NULL || r->p[1] == '\0') {
                return PP_ERROR_JSON_SYNTAX;
            }
            c = (uint8_t)values[found - escapes];
            r->p += 2;
        }
        if (c < 0) {
            return PP_ERROR_JSON_SYNTAX;
        }
        if (out != NULL) {
            if (*from == '\\') {
                written += pp_put_utf8(c, out + written);
            } else {
                out[written++] = (char)c;
            }
        }
    }
    if (r->p >= r->end) {
        return PP_ERROR_JSON_SYNTAX;
    }
    *len = out != NULL ? written : (size_t)(r->p - start);
    r->p++;
    return PP_OK;
}

/** Reads the JSON string at the reader to the scratch of the reader. */
static pp_error pp_read_string(pp_json_reader *r, const char **text, size_t *len) {
    const char *start = r->p;
    pp_error error = pp_scan_string(r, true, NULL, len);
    if (error != PP_OK) {
        return error;
    }
    if (*len + 1 > r->scratch_capacity) {
        size_t capacity = *len + 1 > 2 * r->scratch_capacity ? *len + 1 : 2 * r->scratch_capacity;
        char *scratch = realloc(r->scratch, capacity);
        if (scratch == NULL) {
            return PP_ERROR_OUT_OF_MEMORY;
        }
        r->scratch = scratch;
        r->scratch_capacity = capacity;
    }
    r->p = start;
    error = pp_scan_string(r, true, r->scratch, len);
    *text = r->scratch;
    return error;
}

/** Reads the key of an object and the `:` after it, to the scratch of the reader. */
static pp_error pp_read_key(pp_json_reader *r, const char **key, size_t *len) {
    if (pp_peek(r) != '"') {
        return PP_ERROR_JSON_SYNTAX;
    }
    pp_error error = pp_read_string(r, key, len);
    if (error == PP_OK && !pp_eat(r, ':')) {
        return PP_ERROR_JSON_SYNTAX;
    }
    return error;
}

/** Checks if the `len` `text` is the `name`. */
static bool pp_is_name(const char *text, size_t len, const char *name) {
    return strncmp(text, name, len) == 0 && strlen(name) == len;
}

/** Gets the tag number of the `key` of a field or a case, which is only digits, or 0. */
static uint16_t pp_parse_tag(const char *key, size_t len) {
    uint64_t tag;
    if (len == 0 || key[0] == '0' || key[0] == '+' || !pp_parse_u64(key, len, &tag)) {
        return 0;
    }
    return tag <= UINT16_MAX ? (uint16_t)tag : 0;
}

/**
 * Reads the base-64 JSON string at the reader to the scratch of the reader, as bytes.
 *
 * - The bytes are decoded in place: the 3 bytes of 4 characters go where the characters began.
 */
static pp_error pp_read_base64(pp_json_reader *r, const uint8_t **bytes, size_t *len) {
    const char *text;
    size_t text_len;
    pp_error error = pp_read_string(r, &text, &text_len);
    if (error != PP_OK) {
        return error;
    }
    uint8_t *decoded = (uint8_t *)r->scratch;
    *bytes = decoded;
    return pp_base64_decode(text, text_len, decoded, len) ? PP_OK : PP_ERROR_JSON_VALUE;
}

/** Copies the `len` bytes to the arena, with a 0 byte after them. */
static void *pp_copy_to_arena(pp_json_reader *r, const void *bytes, size_t len) {
    uint8_t *copy = len == SIZE_MAX ? NULL : pp_arena_alloc(r->arena, len + 1, 1);
    if (copy != NULL) {
        if (len > 0) {
            memcpy(copy, bytes, len);
        }
        copy[len] = 0;
    }
    return copy;
}

/* Skipping */

/** The most nested arrays and objects allowed while skipping an unknown JSON value. */
#define PP_JSON_MAX_SKIP_DEPTH 128

/** The state of a skip of a value, tracking nested arrays and objects. */
typedef struct pp_skipper {
    char stack[PP_JSON_MAX_SKIP_DEPTH];
    size_t len;
} pp_skipper;

/** Pushes the `close` character of an array or an object to the stack of the `s`. */
static pp_error pp_skipper_push(pp_skipper *s, char close) {
    if (s->len == sizeof s->stack) {
        return PP_ERROR_NESTED_TOO_DEEP;
    }
    s->stack[s->len++] = close;
    return PP_OK;
}

/** Scans a JSON number at the reader. */
static pp_error pp_scan_number(pp_json_reader *r, pp_json_number *number);

/** Skips the scalar or the start of the array or object at the reader. */
static pp_error pp_skip_item(pp_json_reader *r, pp_skipper *s, bool *is_open) {
    char c = pp_peek(r);
    size_t len;
    pp_json_number number;
    *is_open = false;
    switch (c) {
        case '"':
            return pp_scan_string(r, false, NULL, &len);
        case 't':
            return pp_eat_literal(r, "true", 4);
        case 'f':
            return pp_eat_literal(r, "false", 5);
        case 'n':
            return pp_eat_literal(r, "null", 4);
        case '[':
        case '{':
            if (s->len == sizeof s->stack) {
                return PP_ERROR_NESTED_TOO_DEEP;
            }
            r->p++;
            if (pp_eat(r, c == '[' ? ']' : '}')) {
                return PP_OK;
            }
            *is_open = true;
            return pp_skipper_push(s, c == '[' ? ']' : '}');
        default:
            return pp_scan_number(r, &number);
    }
}

/** Skips the key of an object and the `:` after it. */
static pp_error pp_skip_key(pp_json_reader *r) {
    size_t len;
    if (pp_peek(r) != '"') {
        return PP_ERROR_JSON_SYNTAX;
    }
    pp_error error = pp_scan_string(r, false, NULL, &len);
    return error != PP_OK || pp_eat(r, ':') ? error : PP_ERROR_JSON_SYNTAX;
}

/** Skips the value at the reader up to the maximum skip depth. */
static pp_error pp_skip_value(pp_json_reader *r) {
    pp_skipper s;
    s.len = 0;
    bool is_open;
    pp_error error = pp_skip_item(r, &s, &is_open);
    if (error == PP_OK && is_open && s.stack[0] == '}') {
        error = pp_skip_key(r);
    }
    while (error == PP_OK && s.len > 0) {
        char close = s.stack[s.len - 1];
        if (is_open || pp_eat(r, ',')) {
            if (!is_open && close == '}') {
                error = pp_skip_key(r);
            }
            if (error == PP_OK) {
                error = pp_skip_item(r, &s, &is_open);
            }
            if (error == PP_OK && is_open && s.stack[s.len - 1] == '}') {
                error = pp_skip_key(r);
            }
            is_open = is_open && error == PP_OK;
            continue;
        }
        error = pp_eat(r, close) ? PP_OK : PP_ERROR_JSON_SYNTAX;
        s.len--;
    }
    return error;
}

/* Numbers */

static pp_error pp_scan_number(pp_json_reader *r, pp_json_number *number) {
    *number = (pp_json_number){PP_NUMBER_F64, 0, 0, NULL, 0};
    pp_peek(r);
    const char *p = r->p;
    const char *end = r->end;
    bool is_negative = p < end && *p == '-';
    p += is_negative ? 1 : 0;
    if (p >= end || *p < '0' || *p > '9') {
        return is_negative ? PP_ERROR_JSON_SYNTAX : pp_wrong_type(r);
    }
    uint64_t magnitude = 0;
    bool is_overflow = false;
    const char *digits = p;
    for (; p < end && *p >= '0' && *p <= '9' && (p == digits || *digits != '0'); p++) {
        unsigned digit = (unsigned)(*p - '0');
        is_overflow = is_overflow || magnitude > (UINT64_MAX - digit) / 10;
        magnitude = magnitude * 10 + digit;
    }
    bool is_float = false;
    if (p < end && *p == '.') {
        is_float = true;
        const char *fraction = ++p;
        while (p < end && *p >= '0' && *p <= '9') {
            p++;
        }
        if (p == fraction) {
            return PP_ERROR_JSON_SYNTAX;
        }
    }
    if (p < end && (*p == 'e' || *p == 'E')) {
        is_float = true;
        p += p + 1 < end && (p[1] == '+' || p[1] == '-') ? 2 : 1;
        const char *exponent = p;
        while (p < end && *p >= '0' && *p <= '9') {
            p++;
        }
        if (p == exponent) {
            return PP_ERROR_JSON_SYNTAX;
        }
    }
    number->text = r->p;
    number->len = (size_t)(p - r->p);
    r->p = p;
    number->kind = PP_NUMBER_F64;
    bool is_integer = !is_float && !is_overflow;
    if (is_integer && !is_negative) {
        number->kind = PP_NUMBER_U64;
        number->u64 = magnitude;
    } else if (is_integer && magnitude != 0 && magnitude <= (uint64_t)INT64_MAX + 1) {
        number->kind = PP_NUMBER_I64;
        number->i64 = magnitude == (uint64_t)INT64_MAX + 1 ? INT64_MIN : -(int64_t)magnitude;
    }
    return PP_OK;
}

/** Stores the `value` in the integer of the `size` at the `out`, which it is in the range of. */
static void pp_store_integer(void *out, size_t size, uint64_t value) {
    uint8_t u8 = (uint8_t)value;
    uint16_t u16 = (uint16_t)value;
    uint32_t u32 = (uint32_t)value;
    switch (size) {
        case 1:
            memcpy(out, &u8, size);
            return;
        case 2:
            memcpy(out, &u16, size);
            return;
        case 4:
            memcpy(out, &u32, size);
            return;
        default:
            memcpy(out, &value, sizeof value);
            return;
    }
}

/** Checks if the `kind` is a signed integer, or a time stored as one. */
static bool pp_is_signed(pp_kind kind) {
    return kind >= PP_KIND_I8;
}

/**
 * Stores the integer `number` in the integer of the `type`.
 *
 * Fails when the number isn't an integer, or it is out of the range of the `type`.
 */
static pp_error pp_store_number(const pp_type *type, const pp_json_number *number, void *out) {
    if (number->kind == PP_NUMBER_F64) {
        return PP_ERROR_JSON_VALUE;
    }
    unsigned bits = (unsigned)(8 * type->size);
    if (type->kind == PP_KIND_U128 || type->kind == PP_KIND_I128) {
        bool is_negative = number->kind == PP_NUMBER_I64;
        if (type->kind == PP_KIND_U128 && is_negative) {
            return PP_ERROR_JSON_VALUE;
        }
        uint64_t low = is_negative ? (uint64_t)number->i64 : number->u64;
        uint64_t high = is_negative ? UINT64_MAX : 0;
        memcpy(out, &low, sizeof low);
        memcpy((uint8_t *)out + sizeof low, &high, sizeof high);
        return PP_OK;
    }
    if (!pp_is_signed(type->kind)) {
        uint64_t max = bits == 64 ? UINT64_MAX : (UINT64_C(1) << bits) - 1;
        if (number->kind != PP_NUMBER_U64 || number->u64 > max) {
            return PP_ERROR_JSON_VALUE;
        }
        pp_store_integer(out, type->size, number->u64);
        return PP_OK;
    }
    int64_t max = (int64_t)((UINT64_C(1) << (bits - 1)) - 1);
    int64_t min = -max - 1;
    if (number->kind == PP_NUMBER_U64 ? number->u64 > (uint64_t)max : number->i64 < min) {
        return PP_ERROR_JSON_VALUE;
    }
    uint64_t value = number->kind == PP_NUMBER_U64 ? number->u64 : (uint64_t)number->i64;
    pp_store_integer(out, type->size, value);
    return PP_OK;
}

/* Scalars */

static pp_error pp_read_bool(pp_json_reader *r, void *out) {
    char c = pp_peek(r);
    if (c != 't' && c != 'f') {
        return pp_wrong_type(r);
    }
    bool value = c == 't';
    memcpy(out, &value, sizeof value);
    return value ? pp_eat_literal(r, "true", 4) : pp_eat_literal(r, "false", 5);
}

/** Reads a float, which is a `float` when `is_f32`: a number, `NaN`, `Infinity` or `-Infinity`. */
static pp_error pp_read_float(pp_json_reader *r, bool is_f32, void *out) {
    double value;
    if (pp_peek(r) == '"') {
        const char *text;
        size_t len;
        pp_error error = pp_read_string(r, &text, &len);
        if (error != PP_OK) {
            return error;
        }
        bool is_negative = pp_is_name(text, len, "-Infinity");
        if (!pp_is_name(text, len, "NaN") && !pp_is_name(text, len, "Infinity") && !is_negative) {
            return PP_ERROR_JSON_VALUE;
        }
        value = is_negative ? -(double)INFINITY : (double)INFINITY;
        if (text[0] == 'N') {
            value = (double)NAN;
        }
    } else {
        pp_json_number number;
        pp_error error = pp_scan_number(r, &number);
        if (error == PP_OK && number.kind == PP_NUMBER_F64) {
            error = pp_parse_double(number.text, number.len, &value);
        } else if (error == PP_OK && is_f32) {
            float f = number.kind == PP_NUMBER_U64 ? (float)number.u64 : (float)number.i64;
            value = (double)f;
        } else if (error == PP_OK) {
            value = number.kind == PP_NUMBER_U64 ? (double)number.u64 : (double)number.i64;
        }
        if (error != PP_OK) {
            return error;
        }
    }
    value = value == 0 ? 0.0 : value;
    if (is_f32) {
        float f = (float)value;
        if (isinf(f) && !isinf(value)) {
            return PP_ERROR_JSON_VALUE;
        }
        if (f == 0) {
            f = 0.0F;
        }
        memcpy(out, &f, sizeof f);
    } else {
        memcpy(out, &value, sizeof value);
    }
    return PP_OK;
}

/** Reads an `f16`: a number read as the nearest `f16`, `NaN`, `Infinity` or `-Infinity`. */
static pp_error pp_read_f16(pp_json_reader *r, void *out) {
    double value;
    pp_error error = pp_read_float(r, false, &value);
    if (error != PP_OK) {
        return error;
    }
    pp_f16 f = pp_f16_from_f64(value);
    if (isfinite(value) && (f.bits & 0x7C00U) == 0x7C00U) {
        return PP_ERROR_JSON_VALUE;
    }
    memcpy(out, &f, sizeof f);
    return PP_OK;
}

/** Reads a probability of the `type`: a number from 0 to 1, read as the nearest probability. */
static pp_error pp_read_probability(pp_json_reader *r, const pp_type *type, void *out) {
    pp_json_number number;
    pp_error error = pp_scan_number(r, &number);
    double value = number.kind == PP_NUMBER_U64 ? (double)number.u64 : -1.0;
    if (error == PP_OK && number.kind == PP_NUMBER_F64) {
        error = pp_parse_double(number.text, number.len, &value);
    }
    if (error == PP_OK && !(value >= 0 && value <= 1)) {
        error = PP_ERROR_JSON_VALUE;
    }
    if (error != PP_OK) {
        return error;
    }
    if (type->kind == PP_KIND_P8) {
        pp_p8 p = pp_p8_from_f64(value);
        memcpy(out, &p, sizeof p);
    } else if (type->kind == PP_KIND_P16) {
        pp_p16 p = pp_p16_from_f64(value);
        memcpy(out, &p, sizeof p);
    } else {
        pp_p32 p = pp_p32_from_f64(value);
        memcpy(out, &p, sizeof p);
    }
    return PP_OK;
}

/** Gets the number of bytes of the UTF-8 character that starts with the `first` byte. */
static size_t pp_utf8_size(uint8_t first) {
    if (first < 0x80) {
        return 1;
    }
    if (first < 0xE0) {
        return 2;
    }
    return first < 0xF0 ? 3 : 4;
}

/** Reads the `len` UTF-8 `text` as one `char`. */
static pp_error pp_char_from_text(const char *text, size_t len, void *out) {
    const uint8_t *p = (const uint8_t *)text;
    if (len == 0 || len != pp_utf8_size(p[0])) {
        return PP_ERROR_JSON_VALUE;
    }
    static const uint8_t first_masks[] = {0, 0x7F, 0x1F, 0x0F, 0x07};
    pp_char c = p[0] & first_masks[len];
    for (size_t i = 1; i < len; i++) {
        c = (c << 6) | (p[i] & 0x3FU);
    }
    memcpy(out, &c, sizeof c);
    return PP_OK;
}

/** Reads the case of an enum from its name, or the text of its tag number. */
static pp_error pp_enum_from_text(const pp_type *type, const char *text, size_t len, void *out) {
    const pp_enum_info *info = PP_INFO(pp_enum_info, type);
    uint16_t tag = 0;
    for (size_t i = 0; i < info->count && tag == 0; i++) {
        tag = pp_is_name(text, len, info->cases[i].name) ? info->cases[i].tag : 0;
    }
    tag = tag == 0 ? pp_parse_tag(text, len) : tag;
    memcpy(out, &tag, sizeof tag);
    return tag == 0 ? PP_ERROR_JSON_UNKNOWN_NAME : PP_OK;
}

/** Checks if the `text` of an integer has more digits than a `bigint` has in JSON. */
static bool pp_is_long_integer(const char *text, size_t len) {
    size_t start = 0;
    while (start < len && (text[start] == '-' || text[start] == '0')) {
        start++;
    }
    return len - start > PP_BIGINT_JSON_DIGITS;
}

/** Reads the value of the `type` from its `len` `text`, for a type that is text in JSON. */
static pp_error pp_from_text(
    pp_json_reader *r,
    const pp_type *type,
    const char *text,
    size_t len,
    void *out
) {
    bool is_valid;
    switch (type->kind) {
        case PP_KIND_U64:
            is_valid = pp_parse_u64(text, len, out);
            break;
        case PP_KIND_U128:
            is_valid = pp_parse_u128(text, len, out);
            break;
        case PP_KIND_I128:
            is_valid = pp_parse_i128(text, len, out);
            break;
        case PP_KIND_I64:
        case PP_KIND_MILLITIME:
        case PP_KIND_MICROTIME:
        case PP_KIND_NANOTIME:
        case PP_KIND_DURATION:
            is_valid = pp_parse_i64(text, len, out);
            break;
        case PP_KIND_UUID:
            is_valid = pp_parse_uuid(text, len, out);
            break;
        case PP_KIND_DATE:
            is_valid = pp_parse_date(text, len, out);
            break;
        case PP_KIND_TIMEOFDAY:
            is_valid = pp_parse_time_of_day(text, len, out);
            break;
        case PP_KIND_CHAR:
            return pp_char_from_text(text, len, out);
        case PP_KIND_ENUM:
            return pp_enum_from_text(type, text, len, out);
        case PP_KIND_F128:
            is_valid = pp_f128_from_text(text, len, out) == PP_OK;
            break;
        case PP_KIND_FIXED64:
        case PP_KIND_FIXED128:
            is_valid = pp_fixed_from_text(type, text, len, out) == PP_OK;
            break;
        case PP_KIND_BIGINT: {
            if (pp_is_long_integer(text, len)) {
                return PP_ERROR_JSON_VALUE;
            }
            pp_error error = pp_bigint_from_text(text, len, r->arena, out);
            return error == PP_ERROR_INVALID_BIG_INT ? PP_ERROR_JSON_VALUE : error;
        }
        default: {
            pp_string string = {pp_copy_to_arena(r, text, len), len};
            memcpy(out, &string, sizeof string);
            return string.data == NULL ? PP_ERROR_OUT_OF_MEMORY : PP_OK;
        }
    }
    return is_valid ? PP_OK : PP_ERROR_JSON_VALUE;
}

/**
 * Reads a value that is a JSON string, or a JSON number for an integer or an enum.
 *
 * - A `fixed<P, S>` or a `bigint` is read from the text of an integer number too.
 */
static pp_error pp_read_text_value(pp_json_reader *r, const pp_type *type, void *out) {
    if (pp_peek(r) != '"') {
        bool is_text_number = type->kind == PP_KIND_FIXED64 || type->kind == PP_KIND_FIXED128 ||
            type->kind == PP_KIND_BIGINT;
        bool is_number = type->kind == PP_KIND_ENUM || type->kind <= PP_KIND_I128 ||
            (type->kind >= PP_KIND_MILLITIME && type->kind <= PP_KIND_DURATION) || is_text_number;
        if (!is_number) {
            return pp_wrong_type(r);
        }
        pp_json_number number;
        pp_error error = pp_scan_number(r, &number);
        if (error == PP_OK && is_text_number) {
            bool is_integer = number.kind != PP_NUMBER_F64;
            return is_integer ? pp_from_text(r, type, number.text, number.len, out)
                              : PP_ERROR_JSON_VALUE;
        }
        if (error != PP_OK || type->kind != PP_KIND_ENUM) {
            return error != PP_OK ? error : pp_store_number(type, &number, out);
        }
        bool is_tag = number.kind == PP_NUMBER_U64 && number.u64 != 0 && number.u64 <= UINT16_MAX;
        uint16_t tag = (uint16_t)number.u64;
        memcpy(out, &tag, sizeof tag);
        return is_tag ? PP_OK : PP_ERROR_JSON_VALUE;
    }
    const char *text;
    size_t len;
    pp_error error = pp_read_string(r, &text, &len);
    return error != PP_OK ? error : pp_from_text(r, type, text, len, out);
}

/** Reads an integer of 32 bits or less, which is a JSON number. */
static pp_error pp_read_small_integer(pp_json_reader *r, const pp_type *type, void *out) {
    pp_json_number number;
    pp_error error = pp_scan_number(r, &number);
    return error != PP_OK ? error : pp_store_number(type, &number, out);
}

/* Elements */

/** Adds a new element of zeros to the `elements`, and gets it. */
static void *pp_add_element(pp_json_elements *elements) {
    if (elements->count == elements->capacity) {
        size_t capacity = elements->capacity == 0 ? 8 : 2 * elements->capacity;
        if (capacity > SIZE_MAX / elements->stride) {
            return NULL;
        }
        uint8_t *data = realloc(elements->data, capacity * elements->stride);
        if (data == NULL) {
            return NULL;
        }
        elements->data = data;
        elements->capacity = capacity;
    }
    uint8_t *element = elements->data + elements->count * elements->stride;
    memset(element, 0, elements->stride);
    elements->count++;
    return element;
}

/** Moves the `elements` to the arena, as the list at the `out`. */
static pp_error pp_store_elements(
    pp_json_reader *r,
    pp_json_elements *elements,
    size_t align,
    void *out
) {
    pp_list_layout list = {NULL, elements->count};
    if (elements->count > 0) {
        list.data = pp_arena_alloc(r->arena, elements->count * elements->stride, align);
        if (list.data == NULL) {
            return PP_ERROR_OUT_OF_MEMORY;
        }
        memcpy(list.data, elements->data, elements->count * elements->stride);
    }
    memcpy(out, &list, sizeof list);
    return PP_OK;
}

/** Reads the JSON array of the elements of a list or a set to the `elements`. */
static pp_error pp_read_elements(
    pp_json_reader *r,
    const pp_type *element,
    int levels,
    pp_json_elements *elements
) {
    pp_error error = pp_enter(r, '[');
    bool first = true;
    bool has = error == PP_OK;
    while (error == PP_OK && has) {
        error = pp_next_item(r, ']', &first, &has);
        if (error == PP_OK && has) {
            void *at = pp_add_element(elements);
            error = at == NULL ? PP_ERROR_OUT_OF_MEMORY : pp_read_value(r, element, levels, at);
        }
    }
    return error;
}

/** Reads the bytes of a list or an array of `u8` values, which is base 64. */
static pp_error pp_read_byte_list(pp_json_reader *r, const pp_type *type, void *out) {
    if (type->kind == PP_KIND_ARRAY) {
        const char *text;
        size_t text_len;
        pp_error error = pp_read_string(r, &text, &text_len);
        if (error != PP_OK) {
            return error;
        }
        size_t expected = PP_INFO(pp_array_info, type)->len;
        size_t groups = expected / 3 + (expected % 3 != 0 ? 1 : 0);
        if (groups > SIZE_MAX / 4 || text_len != groups * 4) {
            return PP_ERROR_JSON_VALUE;
        }
        uint8_t *decoded = (uint8_t *)r->scratch;
        size_t len = 0;
        if (!pp_base64_decode(text, text_len, decoded, &len) || len != expected) {
            return PP_ERROR_JSON_VALUE;
        }
        if (len > 0) {
            memcpy(out, decoded, len);
        }
        return PP_OK;
    }
    const uint8_t *bytes;
    size_t len;
    pp_error error = pp_read_base64(r, &bytes, &len);
    if (error != PP_OK) {
        return error;
    }
    pp_list_layout list = {len == 0 ? NULL : pp_copy_to_arena(r, bytes, len), len};
    memcpy(out, &list, sizeof list);
    return len > 0 && list.data == NULL ? PP_ERROR_OUT_OF_MEMORY : PP_OK;
}

static pp_error pp_read_array(pp_json_reader *r, const pp_type *type, int levels, void *out) {
    const pp_array_info *info = PP_INFO(pp_array_info, type);
    if (info->element->kind == PP_KIND_U8) {
        return pp_read_byte_list(r, type, out);
    }
    pp_error error = pp_enter(r, '[');
    bool first = true;
    bool has = error == PP_OK;
    size_t count = 0;
    while (error == PP_OK && has) {
        error = pp_next_item(r, ']', &first, &has);
        if (error == PP_OK && has) {
            uint8_t *at = (uint8_t *)out + count * info->element->size;
            error = count == info->len ? PP_ERROR_JSON_VALUE
                                       : pp_read_value(r, info->element, levels, at);
            count++;
        }
    }
    return error == PP_OK && count != info->len ? PP_ERROR_JSON_VALUE : error;
}

static pp_error pp_read_list(pp_json_reader *r, const pp_type *type, int levels, void *out) {
    const pp_type *element = PP_INFO(pp_list_info, type)->element;
    if (element->kind == PP_KIND_U8 && type->kind == PP_KIND_LIST) {
        return pp_read_byte_list(r, type, out);
    }
    pp_json_elements elements = {NULL, 0, 0, element->size};
    pp_error error = pp_read_elements(r, element, levels, &elements);
    if (error == PP_OK && type->kind == PP_KIND_SET) {
        error = pp_sort_elements(
            element,
            elements.data,
            element->size,
            elements.count,
            levels,
            PP_ERROR_JSON_REPEATED
        );
    }
    if (error == PP_OK) {
        error = pp_store_elements(r, &elements, element->align, out);
    }
    free(elements.data);
    return error;
}

static pp_error pp_read_bitset(pp_json_reader *r, void *out) {
    pp_json_elements elements = {NULL, 0, 0, sizeof(bool)};
    pp_error error = pp_read_elements(r, &pp_bool_type, 0, &elements);
    pp_bitset bitset = {NULL, elements.count};
    uint8_t *bits = NULL;
    if (error == PP_OK && elements.count > 0) {
        bits = pp_arena_zeros(r->arena, (elements.count + 7) / 8, 1);
        error = bits == NULL ? PP_ERROR_OUT_OF_MEMORY : PP_OK;
    }
    for (size_t i = 0; error == PP_OK && i < elements.count; i++) {
        bits[i / 8] = (uint8_t)(bits[i / 8] | (elements.data[i] << (i % 8)));
    }
    bitset.bits = bits;
    memcpy(out, &bitset, sizeof bitset);
    free(elements.data);
    return error;
}

/* Maps */

/** Checks if the values of the `type` are text as the keys of a map, which is then an object. */
static bool pp_is_text_key(const pp_type *type) {
    switch (type->kind) {
        case PP_KIND_BOOL:
        case PP_KIND_F32:
        case PP_KIND_F64:
        case PP_KIND_F16:
        case PP_KIND_F128:
        case PP_KIND_P8:
        case PP_KIND_P16:
        case PP_KIND_P32:
        case PP_KIND_BITSET:
        case PP_KIND_STRUCT:
        case PP_KIND_MESSAGE:
        case PP_KIND_VARIANT:
        case PP_KIND_ARRAY:
        case PP_KIND_LIST:
        case PP_KIND_SET:
        case PP_KIND_MAP:
        case PP_KIND_OPTION:
        case PP_KIND_OPTION_BOX:
            return false;
        case PP_KIND_BOX:
            return pp_is_text_key(PP_INFO(pp_option_info, type)->base);
        default:
            return true;
    }
}

/**
 * Reads the key of a map whose keys are text, and the `:` after it.
 *
 * - An integer of 32 bits or less is a number in the quotes, with no escapes.
 * - Any other key is read from the text of the key.
 */
static pp_error pp_read_map_key(pp_json_reader *r, const pp_type *type, void *out) {
    if (type->kind == PP_KIND_BOX) {
        const pp_type *base = PP_INFO(pp_option_info, type)->base;
        void *target = pp_arena_zeros(r->arena, base->size, base->align);
        memcpy(out, (const void *)&target, sizeof target);
        return target == NULL ? PP_ERROR_OUT_OF_MEMORY : pp_read_map_key(r, base, target);
    }
    if (pp_peek(r) != '"') {
        return PP_ERROR_JSON_SYNTAX;
    }
    pp_error error;
    if (type->kind > PP_KIND_BOOL && type->kind <= PP_KIND_I128 && type->size <= 4) {
        r->p++;
        pp_json_number number;
        bool is_number = r->p < r->end && (*r->p == '-' || (*r->p >= '0' && *r->p <= '9'));
        error = is_number ? pp_scan_number(r, &number) : PP_ERROR_JSON_VALUE;
        bool is_quoted = r->p < r->end && *r->p == '"';
        error = error == PP_OK && !is_quoted ? PP_ERROR_JSON_VALUE : error;
        r->p += error == PP_OK ? 1 : 0;
        error = error == PP_OK ? pp_store_number(type, &number, out) : error;
    } else {
        const char *text;
        size_t len;
        error = pp_read_string(r, &text, &len);
        error = error == PP_OK ? pp_from_text(r, type, text, len, out) : error;
    }
    return error == PP_OK && !pp_eat(r, ':') ? PP_ERROR_JSON_SYNTAX : error;
}

/** Reads an entry of a map whose keys aren't text: a JSON array of the key and the value. */
static pp_error pp_read_map_pair(
    pp_json_reader *r,
    const pp_map_info *info,
    int levels,
    uint8_t *entry
) {
    pp_error error = pp_enter(r, '[');
    bool first = true;
    bool has = false;
    for (int i = 0; i < 2 && error == PP_OK; i++) {
        error = pp_next_item(r, ']', &first, &has);
        error = error == PP_OK && !has ? PP_ERROR_JSON_VALUE : error;
        if (error == PP_OK) {
            const pp_type *type = i == 0 ? info->key : info->value;
            error = pp_read_value(r, type, levels, entry + (i == 0 ? 0 : info->value_offset));
        }
    }
    return error == PP_OK ? pp_end_array(r, &first) : error;
}

static pp_error pp_read_map(pp_json_reader *r, const pp_type *type, int levels, void *out) {
    const pp_map_info *info = PP_INFO(pp_map_info, type);
    bool is_object = pp_is_text_key(info->key);
    char close = is_object ? '}' : ']';
    pp_json_elements entries = {NULL, 0, 0, info->entry_size};
    pp_error error = pp_enter(r, is_object ? '{' : '[');
    bool first = true;
    bool has = error == PP_OK;
    while (error == PP_OK && has) {
        error = pp_next_item(r, close, &first, &has);
        if (error != PP_OK || !has) {
            break;
        }
        uint8_t *entry = pp_add_element(&entries);
        if (entry == NULL) {
            error = PP_ERROR_OUT_OF_MEMORY;
        } else if (is_object) {
            error = pp_read_map_key(r, info->key, entry);
            error = error == PP_OK
                ? pp_read_value(r, info->value, levels, entry + info->value_offset)
                : error;
        } else {
            error = pp_read_map_pair(r, info, levels, entry);
        }
    }
    if (error == PP_OK) {
        error = pp_sort_elements(
            info->key,
            entries.data,
            info->entry_size,
            entries.count,
            levels,
            PP_ERROR_JSON_REPEATED
        );
    }
    if (error == PP_OK) {
        error = pp_store_elements(r, &entries, info->entry_align, out);
    }
    free(entries.data);
    return error;
}

/* Options and Boxes */

/** Checks if the values of the `type` are optional, so an option of them is a JSON array. */
static bool pp_is_optional(const pp_type *type) {
    if (type->kind == PP_KIND_BOX) {
        return pp_is_optional(PP_INFO(pp_option_info, type)->base);
    }
    return type->kind == PP_KIND_OPTION || type->kind == PP_KIND_OPTION_BOX;
}

/** Reads the present base value of the option `type` at the `out`. */
static pp_error pp_read_present(pp_json_reader *r, const pp_type *type, int levels, void *out) {
    void *target = pp_option_present(type, out, r->arena);
    if (target == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    return pp_read_value(r, PP_INFO(pp_option_info, type)->base, levels, target);
}

static pp_error pp_read_option(pp_json_reader *r, const pp_type *type, int levels, void *out) {
    if (!pp_is_optional(PP_INFO(pp_option_info, type)->base)) {
        return pp_peek(r) == 'n' ? pp_eat_literal(r, "null", 4)
                                 : pp_read_present(r, type, levels, out);
    }
    pp_error error = pp_enter(r, '[');
    bool first = true;
    bool has = false;
    error = error == PP_OK ? pp_next_item(r, ']', &first, &has) : error;
    if (error != PP_OK || !has) {
        return error;
    }
    error = pp_read_present(r, type, levels, out);
    return error == PP_OK ? pp_end_array(r, &first) : error;
}

static pp_error pp_read_box(pp_json_reader *r, const pp_type *type, int levels, void *out) {
    const pp_type *base = PP_INFO(pp_option_info, type)->base;
    void *target = pp_arena_zeros(r->arena, base->size, base->align);
    if (target == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    memcpy(out, (const void *)&target, sizeof target);
    return pp_read_value(r, base, levels, target);
}

/* Structs */

/** The fields of a struct that have been read, as bits. */
typedef struct pp_seen_fields {
    uint64_t local[4];
    uint64_t *bits;
} pp_seen_fields;

/**
 * Marks the field at the `index` as read.
 *
 * Fails when it was read before, which is a repeated field.
 */
static pp_error pp_see_field(pp_seen_fields *seen, size_t index) {
    uint64_t bit = UINT64_C(1) << (index % 64);
    if ((seen->bits[index / 64] & bit) != 0) {
        return PP_ERROR_JSON_REPEATED;
    }
    seen->bits[index / 64] |= bit;
    return PP_OK;
}

/**
 * Reads the value of the optional field of the option `type`, unless it is `null` for none.
 *
 * The value of an optional field of an optional type is `null` for a present field of none.
 */
static pp_error pp_read_optional_field(
    pp_json_reader *r,
    const pp_type *type,
    int levels,
    void *out
) {
    if (!pp_is_optional(PP_INFO(pp_option_info, type)->base) && pp_peek(r) == 'n') {
        return pp_eat_literal(r, "null", 4);
    }
    return pp_read_present(r, type, levels, out);
}

/** Reads the value of the field with the `key` of a struct, or skips it for an unknown key. */
static pp_error pp_read_struct_field(
    pp_json_reader *r,
    const pp_struct_info *info,
    const char *key,
    size_t len,
    int levels,
    pp_seen_fields *seen,
    void *out
) {
    for (size_t i = 0; i < info->count; i++) {
        const pp_struct_field *field = &info->fields[i];
        if (!pp_is_name(key, len, field->name)) {
            continue;
        }
        pp_error error = pp_see_field(seen, i);
        if (error != PP_OK) {
            return error;
        }
        uint8_t *at = (uint8_t *)out + field->offset;
        if (field->presence == PP_PRESENCE_REQUIRED) {
            return pp_read_value(r, field->type, levels, at);
        }
        return pp_read_optional_field(r, field->type, levels, at);
    }
    return pp_skip_value(r);
}

/** Reads the fields of a struct from a JSON object. */
static pp_error pp_read_struct_object(
    pp_json_reader *r,
    const pp_struct_info *info,
    int levels,
    pp_seen_fields *seen,
    void *out
) {
    pp_error error = pp_enter(r, '{');
    bool first = true;
    bool has = error == PP_OK;
    while (error == PP_OK && has) {
        error = pp_next_item(r, '}', &first, &has);
        if (error == PP_OK && has) {
            const char *key;
            size_t len;
            error = pp_read_key(r, &key, &len);
            error =
                error == PP_OK ? pp_read_struct_field(r, info, key, len, levels, seen, out) : error;
        }
    }
    for (size_t i = 0; error == PP_OK && i < info->count; i++) {
        bool is_required = info->fields[i].presence == PP_PRESENCE_REQUIRED;
        bool is_seen = (seen->bits[i / 64] >> (i % 64) & 1) != 0;
        error = is_required && !is_seen ? PP_ERROR_JSON_MISSING_FIELD : PP_OK;
    }
    return error;
}

/** Reads the fields of a struct from a JSON array of their values in declaration order. */
static pp_error pp_read_struct_array(
    pp_json_reader *r,
    const pp_struct_info *info,
    int levels,
    void *out
) {
    pp_error error = pp_enter(r, '[');
    bool first = true;
    bool has = true;
    for (size_t i = 0; error == PP_OK && i < info->count; i++) {
        const pp_struct_field *field = &info->fields[i];
        error = pp_next_item(r, ']', &first, &has);
        error = error == PP_OK && !has ? PP_ERROR_JSON_VALUE : error;
        if (error == PP_OK) {
            error = pp_read_value(r, field->type, levels, (uint8_t *)out + field->offset);
        }
    }
    return error == PP_OK ? pp_end_array(r, &first) : error;
}

static pp_error pp_read_struct(pp_json_reader *r, const pp_type *type, int levels, void *out) {
    if (levels <= 0) {
        return PP_ERROR_NESTED_TOO_DEEP;
    }
    const pp_struct_info *info = PP_INFO(pp_struct_info, type);
    if (pp_peek(r) == '[') {
        return pp_read_struct_array(r, info, levels - 1, out);
    }
    pp_seen_fields seen;
    size_t words = (info->count + 63) / 64;
    memset(seen.local, 0, sizeof seen.local);
    seen.bits = words <= 4 ? seen.local : calloc(words, sizeof(uint64_t));
    if (seen.bits == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    pp_error error = pp_read_struct_object(r, info, levels - 1, &seen, out);
    if (seen.bits != seen.local) {
        free(seen.bits);
    }
    return error;
}

/* Messages */

/** Adds the field of the unknown `tag` with the base-64 value at the reader. */
static pp_error pp_read_unknown_field(pp_json_reader *r, uint16_t tag, pp_json_elements *unknown) {
    const uint8_t *bytes;
    size_t len;
    pp_error error = pp_read_base64(r, &bytes, &len);
    if (error != PP_OK) {
        return error;
    }
    pp_unknown_field *field = pp_add_element(unknown);
    if (field == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    field->tag = tag;
    field->value.len = len;
    field->value.data = pp_copy_to_arena(r, bytes, len);
    return field->value.data == NULL ? PP_ERROR_OUT_OF_MEMORY : PP_OK;
}

/** Reads the base-64 encoding of a value of the `type` with the `levels` left. */
static pp_error pp_read_encoded(pp_json_reader *r, const pp_type *type, int levels, void *out) {
    const uint8_t *bytes;
    size_t len;
    pp_error error = pp_read_base64(r, &bytes, &len);
    if (error != PP_OK) {
        return error;
    }
    if (type == NULL) {
        return len == 0 ? PP_OK : PP_ERROR_TOO_LONG;
    }
    return pp_decode_value(
        type,
        len == 0 ? (const uint8_t *)"" : bytes,
        len,
        r->arena,
        levels,
        out
    );
}

/** Reads the value of the field with the `key` of a message, or skips it for an unknown name. */
static pp_error pp_read_message_field(
    pp_json_reader *r,
    const pp_message_info *info,
    const char *key,
    size_t len,
    int levels,
    pp_seen_fields *seen,
    pp_json_elements *unknown,
    void *out
) {
    const pp_message_field *field = NULL;
    for (size_t i = 0; i < info->count && field == NULL; i++) {
        field = pp_is_name(key, len, info->fields[i].name) ? &info->fields[i] : NULL;
    }
    uint16_t tag = field == NULL ? pp_parse_tag(key, len) : 0;
    if (field == NULL && tag == 0) {
        return pp_skip_value(r);
    }
    const pp_message_field *by_tag = tag == 0 ? NULL : pp_message_field_of(info, tag);
    if (field == NULL && by_tag == NULL) {
        return pp_read_unknown_field(r, tag, unknown);
    }
    const pp_message_field *known = field != NULL ? field : by_tag;
    size_t index = (size_t)(known - info->fields);
    pp_error error = pp_see_field(seen, index);
    if (error != PP_OK) {
        return error;
    }
    uint8_t *at = (uint8_t *)out + known->offset;
    if (field != NULL) {
        return pp_read_optional_field(r, known->type, levels, at);
    }
    void *target = pp_option_present(known->type, at, r->arena);
    const pp_type *member = PP_INFO(pp_option_info, known->type)->base;
    return target == NULL ? PP_ERROR_OUT_OF_MEMORY : pp_read_encoded(r, member, levels, target);
}

/** Compares the tag numbers of two unknown fields, for `qsort`. */
static int pp_compare_tags(const void *a, const void *b) {
    uint16_t a_tag = ((const pp_unknown_field *)a)->tag;
    uint16_t b_tag = ((const pp_unknown_field *)b)->tag;
    return (a_tag > b_tag) - (a_tag < b_tag);
}

/** Sorts the unknown fields of a message by tag number, and moves them to the arena. */
static pp_error pp_store_unknown_fields(pp_json_reader *r, pp_json_elements *unknown, void *out) {
    if (unknown->count > 1) {
        qsort(unknown->data, unknown->count, sizeof(pp_unknown_field), pp_compare_tags);
    }
    const pp_unknown_field *fields = (const void *)unknown->data;
    for (size_t i = 1; i < unknown->count; i++) {
        if (fields[i - 1].tag == fields[i].tag) {
            return PP_ERROR_JSON_REPEATED;
        }
    }
    return pp_store_elements(r, unknown, _Alignof(pp_unknown_field), out);
}

static pp_error pp_read_message(pp_json_reader *r, const pp_type *type, int levels, void *out) {
    if (levels <= 0) {
        return PP_ERROR_NESTED_TOO_DEEP;
    }
    const pp_message_info *info = PP_INFO(pp_message_info, type);
    pp_seen_fields seen;
    size_t words = (info->count + 63) / 64;
    memset(seen.local, 0, sizeof seen.local);
    seen.bits = words <= 4 ? seen.local : calloc(words, sizeof(uint64_t));
    if (seen.bits == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    pp_json_elements unknown = {NULL, 0, 0, sizeof(pp_unknown_field)};
    pp_error error = pp_enter(r, '{');
    bool first = true;
    bool has = error == PP_OK;
    while (error == PP_OK && has) {
        error = pp_next_item(r, '}', &first, &has);
        if (error == PP_OK && has) {
            const char *key;
            size_t len;
            error = pp_read_key(r, &key, &len);
            error = error == PP_OK
                ? pp_read_message_field(r, info, key, len, levels - 1, &seen, &unknown, out)
                : error;
        }
    }
    if (error == PP_OK) {
        error = pp_store_unknown_fields(r, &unknown, (uint8_t *)out + info->unknown_offset);
    }
    free(unknown.data);
    if (seen.bits != seen.local) {
        free(seen.bits);
    }
    return error;
}

/* Variants */

/** Reads the case with the `key` of a variant, and its value. */
static pp_error pp_read_case(
    pp_json_reader *r,
    const pp_variant_info *info,
    const char *key,
    size_t len,
    int levels,
    void *out
) {
    const pp_variant_case *variant_case = NULL;
    for (size_t i = 0; i < info->count && variant_case == NULL; i++) {
        variant_case = pp_is_name(key, len, info->cases[i].name) ? &info->cases[i] : NULL;
    }
    uint16_t tag = variant_case != NULL ? variant_case->tag : pp_parse_tag(key, len);
    if (tag == 0) {
        return PP_ERROR_JSON_UNKNOWN_NAME;
    }
    memcpy(out, &tag, sizeof tag);
    void *target = (uint8_t *)out + info->value_offset;
    if (variant_case != NULL) {
        return variant_case->type == NULL ? pp_eat_literal(r, "null", 4)
                                          : pp_read_value(r, variant_case->type, levels, target);
    }
    const pp_variant_case *by_tag = pp_variant_case_of(info, tag);
    if (by_tag != NULL) {
        return pp_read_encoded(r, by_tag->type, levels, target);
    }
    const uint8_t *bytes;
    pp_error error = pp_read_base64(r, &bytes, &len);
    if (error != PP_OK) {
        return error;
    }
    pp_bytes value = {pp_copy_to_arena(r, bytes, len), len};
    memcpy(target, &value, sizeof value);
    return value.data == NULL ? PP_ERROR_OUT_OF_MEMORY : PP_OK;
}

/** Reads a variant from the name of a case without a value. */
static pp_error pp_read_empty_case(pp_json_reader *r, const pp_variant_info *info, void *out) {
    const char *text;
    size_t len;
    pp_error error = pp_read_string(r, &text, &len);
    for (size_t i = 0; error == PP_OK && i < info->count; i++) {
        const pp_variant_case *variant_case = &info->cases[i];
        if (variant_case->type == NULL && pp_is_name(text, len, variant_case->name)) {
            memcpy(out, &variant_case->tag, sizeof variant_case->tag);
            return PP_OK;
        }
    }
    return error != PP_OK ? error : PP_ERROR_JSON_UNKNOWN_NAME;
}

static pp_error pp_read_variant(pp_json_reader *r, const pp_type *type, int levels, void *out) {
    if (levels <= 0) {
        return PP_ERROR_NESTED_TOO_DEEP;
    }
    const pp_variant_info *info = PP_INFO(pp_variant_info, type);
    if (pp_peek(r) == '"') {
        return pp_read_empty_case(r, info, out);
    }
    pp_error error = pp_enter(r, '{');
    bool first = true;
    bool has = false;
    error = error == PP_OK ? pp_next_item(r, '}', &first, &has) : error;
    error = error == PP_OK && !has ? PP_ERROR_JSON_VALUE : error;
    if (error == PP_OK) {
        const char *key;
        size_t len;
        error = pp_read_key(r, &key, &len);
        error = error == PP_OK ? pp_read_case(r, info, key, len, levels - 1, out) : error;
    }
    if (error == PP_OK) {
        error = pp_next_item(r, '}', &first, &has);
        error = error == PP_OK && has ? PP_ERROR_JSON_VALUE : error;
    }
    return error;
}

/* Any */

static pp_error pp_read_value(pp_json_reader *r, const pp_type *type, int levels, void *out) {
    switch (type->kind) {
        case PP_KIND_BOOL:
            return pp_read_bool(r, out);
        case PP_KIND_U8:
        case PP_KIND_U16:
        case PP_KIND_U32:
        case PP_KIND_I8:
        case PP_KIND_I16:
        case PP_KIND_I32:
            return pp_read_small_integer(r, type, out);
        case PP_KIND_F32:
        case PP_KIND_F64:
            return pp_read_float(r, type->kind == PP_KIND_F32, out);
        case PP_KIND_F16:
            return pp_read_f16(r, out);
        case PP_KIND_P8:
        case PP_KIND_P16:
        case PP_KIND_P32:
            return pp_read_probability(r, type, out);
        case PP_KIND_BITSET:
            return pp_read_bitset(r, out);
        case PP_KIND_STRUCT:
            return pp_read_struct(r, type, levels, out);
        case PP_KIND_MESSAGE:
            return pp_read_message(r, type, levels, out);
        case PP_KIND_VARIANT:
            return pp_read_variant(r, type, levels, out);
        case PP_KIND_ARRAY:
            return pp_read_array(r, type, levels, out);
        case PP_KIND_LIST:
        case PP_KIND_SET:
            return pp_read_list(r, type, levels, out);
        case PP_KIND_MAP:
            return pp_read_map(r, type, levels, out);
        case PP_KIND_OPTION:
        case PP_KIND_OPTION_BOX:
            return pp_read_option(r, type, levels, out);
        case PP_KIND_BOX:
            return pp_read_box(r, type, levels, out);
        default:
            return pp_read_text_value(r, type, out);
    }
}

/* Public */

pp_error pp_read_json(
    const pp_type *type,
    const char *json,
    size_t len,
    pp_arena *arena,
    void *value
) {
    if (type == NULL || value == NULL || arena == NULL || (json == NULL && len > 0)) {
        return PP_ERROR_NULL;
    }
    memset(value, 0, type->size);
    json = json == NULL ? "" : json;
    if (!pp_is_utf8((const uint8_t *)json, len)) {
        return PP_ERROR_INVALID_UTF8;
    }
    pp_json_reader r = {json, json + len, arena, PP_JSON_DEPTH, NULL, 0};
    pp_error error = pp_read_value(&r, type, PP_MAX_NESTED_LEVELS, value);
    pp_peek(&r);
    if (error == PP_OK && r.p != r.end) {
        error = PP_ERROR_JSON_SYNTAX;
    }
    free(r.scratch);
    if (error != PP_OK) {
        memset(value, 0, type->size);
    }
    return error;
}
