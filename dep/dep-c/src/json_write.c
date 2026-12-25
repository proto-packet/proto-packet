#include "pp_json.h"

#include <math.h>
#include <stdlib.h>

/**
 * A writer of JSON, which counts the text past the end of its buffer without writing it.
 *
 * - The `error` is the first error of a value, which only a `bigint` has.
 */
typedef struct pp_json_writer {
    char *buffer;
    size_t capacity;
    size_t len;
    pp_error error;
} pp_json_writer;

static void pp_json_value(const pp_type *type, const void *value, pp_json_writer *w);

/* Text */

static void pp_put(pp_json_writer *w, const char *text, size_t len) {
    if (w->len < w->capacity) {
        size_t room = w->capacity - w->len;
        memcpy(w->buffer + w->len, text, len < room ? len : room);
    }
    w->len += len;
}

static void pp_put_char(pp_json_writer *w, char c) {
    pp_put(w, &c, 1);
}

/** Writes the `text`, which needs no escapes, in quotes. */
static void pp_put_quoted(pp_json_writer *w, const char *text, size_t len) {
    pp_put_char(w, '"');
    pp_put(w, text, len);
    pp_put_char(w, '"');
}

/** Gets the escape of the byte `c` in a JSON string as serde_json writes it, or 0 for none. */
static char pp_escape_of(uint8_t c) {
    switch (c) {
        case '"':
            return '"';
        case '\\':
            return '\\';
        case '\b':
            return 'b';
        case '\f':
            return 'f';
        case '\n':
            return 'n';
        case '\r':
            return 'r';
        case '\t':
            return 't';
        default:
            return c < 0x20 ? 'u' : 0;
    }
}

/** Writes the UTF-8 `text` as a JSON string. */
static void pp_put_json_string(pp_json_writer *w, const char *text, size_t len) {
    static const char hex[] = "0123456789abcdef";
    pp_put_char(w, '"');
    size_t start = 0;
    for (size_t i = 0; i < len; i++) {
        uint8_t c = (uint8_t)text[i];
        char escape = pp_escape_of(c);
        if (escape == 0) {
            continue;
        }
        pp_put(w, text + start, i - start);
        start = i + 1;
        if (escape == 'u') {
            char unicode[6] = {'\\', 'u', '0', '0', hex[c >> 4], hex[c & 0xF]};
            pp_put(w, unicode, sizeof unicode);
        } else {
            char short_escape[2] = {'\\', escape};
            pp_put(w, short_escape, sizeof short_escape);
        }
    }
    pp_put(w, text + start, len - start);
    pp_put_char(w, '"');
}

/** Writes the base-64 text of the `bytes` as a JSON string. */
static void pp_put_base64(pp_json_writer *w, const uint8_t *bytes, size_t len) {
    char text[1024];
    pp_put_char(w, '"');
    for (size_t i = 0; i < len; i += 768) {
        size_t chunk = len - i < 768 ? len - i : 768;
        pp_base64_encode(bytes + i, chunk, text);
        pp_put(w, text, pp_base64_len(chunk));
    }
    pp_put_char(w, '"');
}

/* Scalars */

/** Writes the float `value`, which is a `float` when `is_f32`. */
static void pp_put_float(pp_json_writer *w, double value, bool is_f32) {
    char text[PP_TEXT_SIZE];
    if (isnan(value)) {
        pp_put_quoted(w, "NaN", 3);
    } else if (isinf(value)) {
        pp_put_quoted(w, value > 0 ? "Infinity" : "-Infinity", value > 0 ? 8 : 9);
    } else {
        pp_put(w, text, pp_float_text(value, is_f32, text));
    }
}

/** Writes the Unicode scalar value `c` as a JSON string. */
static void pp_put_char_value(pp_json_writer *w, pp_char c) {
    char text[4];
    size_t len;
    if (c < 0x80) {
        text[0] = (char)c;
        len = 1;
    } else if (c < 0x800) {
        text[0] = (char)(0xC0 | (c >> 6));
        text[1] = (char)(0x80 | (c & 0x3F));
        len = 2;
    } else if (c < 0x10000) {
        text[0] = (char)(0xE0 | (c >> 12));
        text[1] = (char)(0x80 | ((c >> 6) & 0x3F));
        text[2] = (char)(0x80 | (c & 0x3F));
        len = 3;
    } else {
        text[0] = (char)(0xF0 | (c >> 18));
        text[1] = (char)(0x80 | ((c >> 12) & 0x3F));
        text[2] = (char)(0x80 | ((c >> 6) & 0x3F));
        text[3] = (char)(0x80 | (c & 0x3F));
        len = 4;
    }
    pp_put_json_string(w, text, len);
}

/** Writes the bits of the `bitset` as a list of `bool` values. */
static void pp_put_bool_list(pp_json_writer *w, pp_bitset bitset) {
    pp_put_char(w, '[');
    for (size_t i = 0; i < bitset.len; i++) {
        if (i > 0) {
            pp_put_char(w, ',');
        }
        bool bit = ((bitset.bits[i / 8] >> (i % 8)) & 1) != 0;
        pp_put(w, bit ? "true" : "false", bit ? 4 : 5);
    }
    pp_put_char(w, ']');
}

/** Writes the case of an enum: its name, or its tag number when it is unknown. */
static void pp_put_enum(pp_json_writer *w, const pp_type *type, uint16_t tag, bool is_key) {
    const char *name = pp_enum_name_of(PP_INFO(pp_enum_info, type), tag);
    char text[PP_TEXT_SIZE];
    if (name != NULL) {
        pp_put_quoted(w, name, strlen(name));
    } else if (is_key) {
        pp_put_quoted(w, text, pp_u64_text(tag, text));
    } else {
        pp_put(w, text, pp_u64_text(tag, text));
    }
}

/** Gets the unsigned integer of the `size` at the `value`. */
static uint64_t pp_load_unsigned(const void *value, size_t size) {
    uint8_t u8;
    uint16_t u16;
    uint32_t u32;
    uint64_t u64;
    switch (size) {
        case 1:
            memcpy(&u8, value, size);
            return u8;
        case 2:
            memcpy(&u16, value, size);
            return u16;
        case 4:
            memcpy(&u32, value, size);
            return u32;
        default:
            memcpy(&u64, value, sizeof u64);
            return u64;
    }
}

/** Gets the signed integer of the `size` at the `value`. */
static int64_t pp_load_signed(const void *value, size_t size) {
    int8_t i8;
    int16_t i16;
    int32_t i32;
    int64_t i64;
    switch (size) {
        case 1:
            memcpy(&i8, value, size);
            return i8;
        case 2:
            memcpy(&i16, value, size);
            return i16;
        case 4:
            memcpy(&i32, value, size);
            return i32;
        default:
            memcpy(&i64, value, sizeof i64);
            return i64;
    }
}

/** Writes the integer or the time of the `type` at the `value`, in quotes when `is_quoted`. */
static void pp_put_integer(
    pp_json_writer *w,
    const pp_type *type,
    const void *value,
    bool is_quoted
) {
    char text[PP_TEXT_SIZE];
    size_t len;
    if (type->kind == PP_KIND_U128) {
        pp_u128 n;
        memcpy(&n, value, sizeof n);
        len = pp_u128_text(n, text);
    } else if (type->kind == PP_KIND_I128) {
        pp_i128 n;
        memcpy(&n, value, sizeof n);
        len = pp_i128_text(n, text);
    } else if (type->kind >= PP_KIND_U8 && type->kind <= PP_KIND_U64) {
        len = pp_u64_text(pp_load_unsigned(value, type->size), text);
    } else {
        len = pp_i64_text(pp_load_signed(value, type->size), text);
    }
    if (is_quoted) {
        pp_put_quoted(w, text, len);
    } else {
        pp_put(w, text, len);
    }
}

/** Checks if the `type` is an integer that is a number in JSON: 32 bits or less. */
static bool pp_is_small_integer(const pp_type *type) {
    switch (type->kind) {
        case PP_KIND_U8:
        case PP_KIND_U16:
        case PP_KIND_U32:
        case PP_KIND_I8:
        case PP_KIND_I16:
        case PP_KIND_I32:
            return true;
        default:
            return false;
    }
}

/** Writes a value that is text in JSON: a date, a time of day, a UUID, a `char` or a string. */
static void pp_put_text_value(pp_json_writer *w, pp_kind kind, const void *value) {
    char text[PP_TEXT_SIZE];
    if (kind == PP_KIND_DATE) {
        pp_date date;
        memcpy(&date, value, sizeof date);
        pp_put_quoted(w, text, pp_date_text(date, text));
    } else if (kind == PP_KIND_TIMEOFDAY) {
        pp_timeofday time;
        memcpy(&time, value, sizeof time);
        pp_put_quoted(w, text, pp_time_of_day_text(time, text));
    } else if (kind == PP_KIND_UUID) {
        pp_uuid uuid;
        memcpy(&uuid, value, sizeof uuid);
        pp_put_quoted(w, text, pp_uuid_text(&uuid, text));
    } else if (kind == PP_KIND_CHAR) {
        pp_char c;
        memcpy(&c, value, sizeof c);
        pp_put_char_value(w, c);
    } else {
        pp_string string;
        memcpy(&string, value, sizeof string);
        pp_put_json_string(w, string.data, string.len);
    }
}

/** Keeps the `error`, unless there is one already. */
static void pp_json_fail(pp_json_writer *w, pp_error error) {
    w->error = w->error == PP_OK ? error : w->error;
}

/**
 * Writes the decimal text of the `bigint` at the `value`, in quotes.
 *
 * - Fails with `PP_ERROR_TOO_LARGE` for more than `PP_BIGINT_JSON_DIGITS` digits.
 */
static void pp_put_bigint_text(pp_json_writer *w, const void *value) {
    pp_bigint bigint;
    memcpy(&bigint, value, sizeof bigint);
    if (bigint.len > PP_BIGINT_JSON_SIZE) {
        pp_json_fail(w, PP_ERROR_TOO_LARGE);
        return;
    }
    size_t len;
    char *text = pp_bigint_text_malloc(bigint, &len);
    if (text == NULL) {
        pp_json_fail(w, PP_ERROR_OUT_OF_MEMORY);
        return;
    }
    size_t digits = text[0] == '-' ? len - 1 : len;
    if (digits > PP_BIGINT_JSON_DIGITS) {
        pp_json_fail(w, PP_ERROR_TOO_LARGE);
    } else {
        pp_put_quoted(w, text, len);
    }
    free(text);
}

/** Writes a number that isn't a JSON number in quotes: an `f128` or a `fixed<P, S>`. */
static void pp_put_number_text(pp_json_writer *w, const pp_type *type, const void *value) {
    char text[PP_NUMBER_TEXT_SIZE];
    if (type->kind == PP_KIND_F128) {
        pp_f128 f;
        memcpy(&f, value, sizeof f);
        pp_put_quoted(w, text, pp_f128_to_text(f, text));
    } else {
        pp_put_quoted(w, text, pp_fixed_to_text(type, value, text));
    }
}

/** Writes a number that is a `double` in JSON: an `f16` or a probability. */
static void pp_put_double(pp_json_writer *w, const pp_type *type, const void *value) {
    double d;
    if (type->kind == PP_KIND_F16) {
        pp_f16 f;
        memcpy(&f, value, sizeof f);
        f.bits = pp_f16_canonical(f);
        d = pp_f16_to_shortest_f64(f);
    } else if (type->kind == PP_KIND_P8) {
        pp_p8 p;
        memcpy(&p, value, sizeof p);
        d = pp_p8_to_f64(p);
    } else if (type->kind == PP_KIND_P16) {
        pp_p16 p;
        memcpy(&p, value, sizeof p);
        d = pp_p16_to_f64(p);
    } else {
        pp_p32 p;
        memcpy(&p, value, sizeof p);
        d = pp_p32_to_f64(p);
    }
    pp_put_float(w, d, false);
}

static void pp_put_scalar(const pp_type *type, const void *value, pp_json_writer *w) {
    switch (type->kind) {
        case PP_KIND_F16:
        case PP_KIND_P8:
        case PP_KIND_P16:
        case PP_KIND_P32:
            pp_put_double(w, type, value);
            return;
        case PP_KIND_F128:
        case PP_KIND_FIXED64:
        case PP_KIND_FIXED128:
            pp_put_number_text(w, type, value);
            return;
        case PP_KIND_BIGINT:
            pp_put_bigint_text(w, value);
            return;
        case PP_KIND_BOOL: {
            bool b;
            memcpy(&b, value, sizeof b);
            pp_put(w, b ? "true" : "false", b ? 4 : 5);
            return;
        }
        case PP_KIND_F32: {
            float f;
            memcpy(&f, value, sizeof f);
            pp_put_float(w, (double)f, true);
            return;
        }
        case PP_KIND_F64: {
            double d;
            memcpy(&d, value, sizeof d);
            pp_put_float(w, d, false);
            return;
        }
        case PP_KIND_BITSET: {
            pp_bitset bitset;
            memcpy(&bitset, value, sizeof bitset);
            pp_put_bool_list(w, bitset);
            return;
        }
        case PP_KIND_ENUM: {
            uint16_t tag;
            memcpy(&tag, value, sizeof tag);
            pp_put_enum(w, type, tag, false);
            return;
        }
        case PP_KIND_U8:
        case PP_KIND_U16:
        case PP_KIND_U32:
        case PP_KIND_I8:
        case PP_KIND_I16:
        case PP_KIND_I32:
            pp_put_integer(w, type, value, false);
            return;
        case PP_KIND_U64:
        case PP_KIND_U128:
        case PP_KIND_I64:
        case PP_KIND_I128:
        case PP_KIND_MILLITIME:
        case PP_KIND_MICROTIME:
        case PP_KIND_NANOTIME:
        case PP_KIND_DURATION:
            pp_put_integer(w, type, value, true);
            return;
        default:
            pp_put_text_value(w, type->kind, value);
            return;
    }
}

/* Keys */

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

/** Writes the `key` of a map whose keys are text. */
static void pp_put_key(const pp_type *type, const void *key, pp_json_writer *w) {
    if (type->kind == PP_KIND_BOX) {
        pp_put_key(PP_INFO(pp_option_info, type)->base, pp_pointer_of(key), w);
    } else if (type->kind == PP_KIND_ENUM) {
        uint16_t tag;
        memcpy(&tag, key, sizeof tag);
        pp_put_enum(w, type, tag, true);
    } else if (pp_is_small_integer(type)) {
        pp_put_integer(w, type, key, true);
    } else {
        pp_put_scalar(type, key, w);
    }
}

/* Structs, Messages and Variants */

/** Writes the `name` of a field and a `:`, after a `,` unless it is the `first`. */
static void pp_put_name(pp_json_writer *w, const char *name, bool *first) {
    if (!*first) {
        pp_put_char(w, ',');
    }
    *first = false;
    pp_put_json_string(w, name, strlen(name));
    pp_put_char(w, ':');
}

static void pp_put_struct(const pp_type *type, const void *value, pp_json_writer *w) {
    const pp_struct_info *info = PP_INFO(pp_struct_info, type);
    bool first = true;
    pp_put_char(w, '{');
    for (size_t i = 0; i < info->count; i++) {
        const pp_struct_field *field = &info->fields[i];
        const void *at = (const uint8_t *)value + field->offset;
        const pp_type *field_type = field->type;
        if (field->presence != PP_PRESENCE_REQUIRED) {
            if (!pp_option_get(field->type, at, &at)) {
                continue;
            }
            field_type = PP_INFO(pp_option_info, field->type)->base;
        }
        pp_put_name(w, field->name, &first);
        pp_json_value(field_type, at, w);
    }
    pp_put_char(w, '}');
}

static void pp_put_message(const pp_type *type, const void *value, pp_json_writer *w) {
    const pp_message_info *info = PP_INFO(pp_message_info, type);
    bool first = true;
    pp_put_char(w, '{');
    for (size_t i = 0; i < info->count; i++) {
        const pp_message_field *field = &info->fields[info->order ? info->order[i] : i];
        const void *base;
        if (pp_option_get(field->type, (const uint8_t *)value + field->offset, &base)) {
            pp_put_name(w, field->name, &first);
            pp_json_value(PP_INFO(pp_option_info, field->type)->base, base, w);
        }
    }
    pp_unknown_fields unknown;
    memcpy(&unknown, (const uint8_t *)value + info->unknown_offset, sizeof unknown);
    for (size_t i = 0; i < unknown.len; i++) {
        char tag[PP_TEXT_SIZE];
        pp_u64_text(unknown.data[i].tag, tag);
        pp_put_name(w, tag, &first);
        pp_put_base64(w, unknown.data[i].value.data, unknown.data[i].value.len);
    }
    pp_put_char(w, '}');
}

static void pp_put_variant(const pp_type *type, const void *value, pp_json_writer *w) {
    const pp_variant_info *info = PP_INFO(pp_variant_info, type);
    uint16_t tag;
    memcpy(&tag, value, sizeof tag);
    const void *target = (const uint8_t *)value + info->value_offset;
    const pp_variant_case *variant_case = pp_variant_case_of(info, tag);
    bool first = true;
    if (variant_case != NULL && variant_case->type == NULL) {
        pp_put_json_string(w, variant_case->name, strlen(variant_case->name));
        return;
    }
    pp_put_char(w, '{');
    if (variant_case != NULL) {
        pp_put_name(w, variant_case->name, &first);
        pp_json_value(variant_case->type, target, w);
    } else {
        char text[PP_TEXT_SIZE];
        pp_u64_text(tag, text);
        pp_bytes bytes;
        memcpy(&bytes, target, sizeof bytes);
        pp_put_name(w, text, &first);
        pp_put_base64(w, bytes.data, bytes.len);
    }
    pp_put_char(w, '}');
}

/* Arrays, Lists, Sets and Maps */

/** Writes the `count` elements at the `data` as a JSON array, or as base 64 for bytes. */
static void pp_put_elements(
    const pp_type *element,
    const uint8_t *data,
    size_t count,
    bool is_set,
    pp_json_writer *w
) {
    if (element->kind == PP_KIND_U8 && !is_set) {
        pp_put_base64(w, data, count);
        return;
    }
    pp_put_char(w, '[');
    for (size_t i = 0; i < count; i++) {
        if (i > 0) {
            pp_put_char(w, ',');
        }
        pp_json_value(element, data + i * element->size, w);
    }
    pp_put_char(w, ']');
}

static void pp_put_map(const pp_type *type, const void *value, pp_json_writer *w) {
    const pp_map_info *info = PP_INFO(pp_map_info, type);
    pp_list_layout map = pp_list_of(value);
    bool is_object = pp_is_text_key(info->key);
    pp_put_char(w, is_object ? '{' : '[');
    for (size_t i = 0; i < map.len; i++) {
        const uint8_t *entry = (const uint8_t *)map.data + i * info->entry_size;
        if (i > 0) {
            pp_put_char(w, ',');
        }
        if (is_object) {
            pp_put_key(info->key, entry, w);
            pp_put_char(w, ':');
        } else {
            pp_put_char(w, '[');
            pp_json_value(info->key, entry, w);
            pp_put_char(w, ',');
        }
        pp_json_value(info->value, entry + info->value_offset, w);
        if (!is_object) {
            pp_put_char(w, ']');
        }
    }
    pp_put_char(w, is_object ? '}' : ']');
}

/* Options and Boxes */

/** Checks if the values of the `type` are optional, so an option of them is a JSON array. */
static bool pp_is_optional(const pp_type *type) {
    if (type->kind == PP_KIND_BOX) {
        return pp_is_optional(PP_INFO(pp_option_info, type)->base);
    }
    return type->kind == PP_KIND_OPTION || type->kind == PP_KIND_OPTION_BOX;
}

static void pp_put_option(const pp_type *type, const void *value, pp_json_writer *w) {
    const pp_type *base_type = PP_INFO(pp_option_info, type)->base;
    const void *base;
    bool present = pp_option_get(type, value, &base);
    if (pp_is_optional(base_type)) {
        pp_put_char(w, '[');
        if (present) {
            pp_json_value(base_type, base, w);
        }
        pp_put_char(w, ']');
    } else if (present) {
        pp_json_value(base_type, base, w);
    } else {
        pp_put(w, "null", 4);
    }
}

/* Any */

static void pp_json_value(const pp_type *type, const void *value, pp_json_writer *w) {
    switch (type->kind) {
        case PP_KIND_STRUCT:
            pp_put_struct(type, value, w);
            return;
        case PP_KIND_MESSAGE:
            pp_put_message(type, value, w);
            return;
        case PP_KIND_VARIANT:
            pp_put_variant(type, value, w);
            return;
        case PP_KIND_ARRAY: {
            const pp_array_info *info = PP_INFO(pp_array_info, type);
            pp_put_elements(info->element, value, info->len, false, w);
            return;
        }
        case PP_KIND_LIST:
        case PP_KIND_SET: {
            pp_list_layout list = pp_list_of(value);
            const pp_type *element = PP_INFO(pp_list_info, type)->element;
            pp_put_elements(element, list.data, list.len, type->kind == PP_KIND_SET, w);
            return;
        }
        case PP_KIND_MAP:
            pp_put_map(type, value, w);
            return;
        case PP_KIND_OPTION:
        case PP_KIND_OPTION_BOX:
            pp_put_option(type, value, w);
            return;
        case PP_KIND_BOX:
            pp_json_value(PP_INFO(pp_option_info, type)->base, pp_pointer_of(value), w);
            return;
        default:
            pp_put_scalar(type, value, w);
            return;
    }
}

/* Public */

pp_error pp_write_json(
    const pp_type *type,
    const void *value,
    char *buffer,
    size_t capacity,
    size_t *len
) {
    if (type == NULL || value == NULL || len == NULL || (buffer == NULL && capacity > 0)) {
        return PP_ERROR_NULL;
    }
    *len = 0;
    size_t encoded_len;
    pp_error error = pp_encoded_len(type, value, &encoded_len);
    if (error != PP_OK) {
        if (capacity > 0) {
            buffer[0] = '\0';
        }
        return error;
    }
    pp_json_writer w = {buffer, capacity, 0, PP_OK};
    pp_json_value(type, value, &w);
    if (w.error != PP_OK) {
        if (capacity > 0) {
            buffer[0] = '\0';
        }
        return w.error;
    }
    *len = w.len;
    if (capacity > 0) {
        buffer[w.len < capacity ? w.len : capacity - 1] = '\0';
    }
    return w.len < capacity ? PP_OK : PP_ERROR_TOO_SHORT;
}

pp_error pp_write_json_arena(
    const pp_type *type,
    const void *value,
    pp_arena *arena,
    pp_string *json
) {
    if (type == NULL || value == NULL || arena == NULL || json == NULL) {
        return PP_ERROR_NULL;
    }
    json->data = NULL;
    json->len = 0;
    size_t len;
    pp_error error = pp_write_json(type, value, NULL, 0, &len);
    if (error != PP_ERROR_TOO_SHORT) {
        return error;
    }
    char *text = len == SIZE_MAX ? NULL : pp_arena_alloc(arena, len + 1, 1);
    if (text == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    pp_json_writer w = {text, len + 1, 0, PP_OK};
    pp_json_value(type, value, &w);
    if (w.error != PP_OK) {
        return w.error;
    }
    text[len] = '\0';
    json->data = text;
    json->len = len;
    return PP_OK;
}
