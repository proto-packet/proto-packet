#include "pp_internal.h"

#include <stdlib.h>

/**
 * A writer of encoded bytes.
 *
 * - A writer counts every byte, and writes the ones that fit in the `capacity` of its `buffer`.
 * - A writer that `checks` checks the values as it goes, and one that doesn't trusts they were.
 */
typedef struct pp_writer {
    uint8_t *buffer;
    size_t capacity;
    size_t pos;
    bool checks;
    bool overflow;
} pp_writer;

static pp_error pp_encode_any(const pp_type *type, const void *value, pp_writer *w, int levels);

/* Writing */

/** Checks if the `len` bytes at the `pos` fit in the buffer of the writer. */
static bool pp_fits(const pp_writer *w, size_t pos, size_t len) {
    return !w->overflow && pos <= w->capacity && len <= w->capacity - pos;
}

/** Advances the position of the writer by `len`, tracking overflow. */
static void pp_advance(pp_writer *w, size_t len) {
    if (w->overflow || len > SIZE_MAX - w->pos) {
        w->overflow = true;
        w->pos = SIZE_MAX;
    } else {
        w->pos += len;
    }
}

/** Writes the `len` `bytes`, or the part of them that fits. */
static void pp_write(pp_writer *w, const void *bytes, size_t len) {
    if (!w->overflow && len > 0 && w->pos < w->capacity) {
        size_t room = w->capacity - w->pos;
        memcpy(w->buffer + w->pos, bytes, len < room ? len : room);
    }
    pp_advance(w, len);
}

/** Writes `len` zeros, or the part of them that fits. */
static void pp_write_zeros(pp_writer *w, size_t len) {
    if (!w->overflow && len > 0 && w->pos < w->capacity) {
        size_t room = w->capacity - w->pos;
        memset(w->buffer + w->pos, 0, len < room ? len : room);
    }
    pp_advance(w, len);
}

static void pp_write_u8(pp_writer *w, uint8_t value) {
    if (!w->overflow && w->pos < w->capacity) {
        w->buffer[w->pos] = value;
    }
    pp_advance(w, 1);
}

static void pp_write_u16(pp_writer *w, uint16_t value) {
    uint8_t bytes[2];
    pp_put_u16(bytes, value);
    pp_write(w, bytes, sizeof bytes);
}

static void pp_write_u32(pp_writer *w, uint32_t value) {
    uint8_t bytes[4];
    pp_put_u32(bytes, value);
    pp_write(w, bytes, sizeof bytes);
}

static void pp_write_u64(pp_writer *w, uint64_t value) {
    uint8_t bytes[8];
    pp_put_u64(bytes, value);
    pp_write(w, bytes, sizeof bytes);
}

/** Sets the `bit` of the byte at the `pos`, which was written. */
static void pp_write_bit(pp_writer *w, size_t pos, uint8_t bit) {
    if (pos < w->capacity) {
        w->buffer[pos] = (uint8_t)(w->buffer[pos] | (1U << bit));
    }
}

/** Writes the end at the `pos`, from the `start` of the end list. */
static pp_error pp_write_end(pp_writer *w, size_t pos, size_t start) {
    if (w->overflow) {
        return PP_ERROR_TOO_LARGE;
    }
    size_t end = w->pos - start;
    if (end > UINT32_MAX) {
        return PP_ERROR_TOO_LARGE;
    }
    if (pp_fits(w, pos, 4)) {
        pp_put_u32(w->buffer + pos, (uint32_t)end);
    }
    return PP_OK;
}

/** Checks that the bytes from the `start` fit in a `u32`. */
static pp_error pp_check_u32_len(const pp_writer *w, size_t start) {
    return w->overflow || w->pos - start > UINT32_MAX ? PP_ERROR_TOO_LARGE : PP_OK;
}

/* Scalars */

static pp_error pp_encode_string(const void *value, pp_writer *w) {
    pp_string string;
    memcpy(&string, value, sizeof string);
    if (string.len == 0) {
        return PP_OK;
    }
    if (string.data == NULL) {
        return PP_ERROR_NULL;
    }
    if (w->checks && !pp_is_utf8((const uint8_t *)string.data, string.len)) {
        return PP_ERROR_INVALID_UTF8;
    }
    pp_write(w, string.data, string.len);
    return PP_OK;
}

static pp_error pp_encode_bitset(const void *value, pp_writer *w) {
    pp_bitset bitset;
    memcpy(&bitset, value, sizeof bitset);
    if (bitset.len == 0) {
        return PP_OK;
    }
    if (bitset.bits == NULL) {
        return PP_ERROR_NULL;
    }
    size_t full = bitset.len / 8;
    unsigned rest = (unsigned)(bitset.len % 8);
    pp_write(w, bitset.bits, full);
    uint8_t last = (uint8_t)(rest == 0 ? 0 : bitset.bits[full] & ((1U << rest) - 1));
    pp_write_u8(w, (uint8_t)(last | (1U << rest)));
    return PP_OK;
}

static pp_error pp_encode_bigint(const void *value, pp_writer *w) {
    pp_bigint bigint;
    memcpy(&bigint, value, sizeof bigint);
    if (bigint.len == 0) {
        return PP_OK;
    }
    if (bigint.data == NULL) {
        return PP_ERROR_NULL;
    }
    if (!pp_bigint_is_valid(bigint)) {
        return PP_ERROR_INVALID_BIG_INT;
    }
    pp_write(w, bigint.data, bigint.len);
    return PP_OK;
}

/** Encodes an `f16` or an `f128`, as the one encoding of its value. */
static void pp_encode_bits_float(const pp_type *type, const void *value, pp_writer *w) {
    if (type->kind == PP_KIND_F16) {
        pp_f16 f;
        memcpy(&f, value, sizeof f);
        pp_write_u16(w, pp_f16_canonical(f));
    } else {
        pp_f128 f;
        memcpy(&f, value, sizeof f);
        pp_u128 bits = pp_f128_canonical(f);
        pp_write_u64(w, bits.low);
        pp_write_u64(w, bits.high);
    }
}

static pp_error pp_encode_scalar(const pp_type *type, const void *value, pp_writer *w) {
    switch (type->kind) {
        case PP_KIND_BOOL: {
            bool b;
            memcpy(&b, value, sizeof b);
            pp_write_u8(w, b ? 1 : 0);
            return PP_OK;
        }
        case PP_KIND_U8:
        case PP_KIND_I8:
        case PP_KIND_P8:
            pp_write(w, value, 1);
            return PP_OK;
        case PP_KIND_U16:
        case PP_KIND_I16:
        case PP_KIND_P16: {
            uint16_t v;
            memcpy(&v, value, sizeof v);
            pp_write_u16(w, v);
            return PP_OK;
        }
        case PP_KIND_F16:
        case PP_KIND_F128:
            pp_encode_bits_float(type, value, w);
            return PP_OK;
        case PP_KIND_FIXED64:
        case PP_KIND_FIXED128:
            if (!pp_fixed_is_valid(type, value)) {
                return PP_ERROR_INVALID_FIXED;
            }
            return pp_encode_scalar(
                type->kind == PP_KIND_FIXED64 ? &pp_i64_type : &pp_i128_type,
                value,
                w
            );
        case PP_KIND_BIGINT:
            return pp_encode_bigint(value, w);
        case PP_KIND_CHAR:
        case PP_KIND_U32:
        case PP_KIND_I32:
        case PP_KIND_DATE:
        case PP_KIND_P32: {
            uint32_t v;
            memcpy(&v, value, sizeof v);
            if (type->kind == PP_KIND_CHAR && !pp_is_char(v)) {
                return PP_ERROR_INVALID_CHAR;
            }
            pp_write_u32(w, v);
            return PP_OK;
        }
        case PP_KIND_TIMEOFDAY:
        case PP_KIND_U64:
        case PP_KIND_I64:
        case PP_KIND_MILLITIME:
        case PP_KIND_MICROTIME:
        case PP_KIND_NANOTIME:
        case PP_KIND_DURATION: {
            uint64_t v;
            memcpy(&v, value, sizeof v);
            if (type->kind == PP_KIND_TIMEOFDAY && v >= PP_DAY_NANOS) {
                return PP_ERROR_INVALID_TIME_OF_DAY;
            }
            pp_write_u64(w, v);
            return PP_OK;
        }
        case PP_KIND_U128: {
            pp_u128 v;
            memcpy(&v, value, sizeof v);
            pp_write_u64(w, v.low);
            pp_write_u64(w, v.high);
            return PP_OK;
        }
        case PP_KIND_I128: {
            pp_i128 v;
            memcpy(&v, value, sizeof v);
            pp_write_u64(w, v.low);
            pp_write_u64(w, (uint64_t)v.high);
            return PP_OK;
        }
        case PP_KIND_F32: {
            float v;
            memcpy(&v, value, sizeof v);
            pp_write_u32(w, pp_f32_canonical(v));
            return PP_OK;
        }
        case PP_KIND_F64: {
            double v;
            memcpy(&v, value, sizeof v);
            pp_write_u64(w, pp_f64_canonical(v));
            return PP_OK;
        }
        case PP_KIND_UUID:
            pp_write(w, value, 16);
            return PP_OK;
        case PP_KIND_STRING:
            return pp_encode_string(value, w);
        case PP_KIND_BITSET:
            return pp_encode_bitset(value, w);
        case PP_KIND_ENUM: {
            uint16_t tag;
            memcpy(&tag, value, sizeof tag);
            if (tag == 0) {
                return PP_ERROR_INVALID_ENUM;
            }
            pp_write_u16(w, tag);
            return PP_OK;
        }
        default:
            return PP_ERROR_INVALID_ENUM;
    }
}

/* Structs */

/** Encodes the `value` of a fixed-size type at the `pos` of the writer. */
static pp_error pp_encode_at(
    const pp_type *type,
    const void *value,
    pp_writer *w,
    size_t pos,
    int levels
) {
    size_t saved = w->pos;
    w->pos = pos;
    pp_error error = pp_encode_any(type, value, w, levels);
    w->pos = saved;
    return error;
}

static pp_error pp_encode_struct(const pp_type *type, const void *value, pp_writer *w, int levels) {
    if (levels <= 0) {
        return PP_ERROR_NESTED_TOO_DEEP;
    }
    const pp_struct_info *info = PP_INFO(pp_struct_info, type);
    size_t start = w->pos;
    size_t ends = start + info->ends_offset;
    pp_write_zeros(w, info->header_size);
    for (size_t i = 0; i < info->count; i++) {
        const pp_struct_field *field = &info->fields[i];
        const pp_type *field_type = field->type;
        const void *field_value = (const uint8_t *)value + field->offset;
        bool present = true;
        if (field->presence != PP_PRESENCE_REQUIRED) {
            present = pp_option_get(field_type, field_value, &field_value);
            field_type = PP_INFO(pp_option_info, field_type)->base;
            if (present && field->presence == PP_PRESENCE_BIT) {
                pp_write_bit(w, start + field->presence_offset, field->presence_bit);
            }
        }
        pp_error error = PP_OK;
        switch (field->layout) {
            case PP_FIELD_BYTES:
                if (present) {
                    error =
                        pp_encode_at(field_type, field_value, w, start + field->place, levels - 1);
                }
                break;
            case PP_FIELD_BIT:
                if (present) {
                    bool b;
                    memcpy(&b, field_value, sizeof b);
                    if (b) {
                        pp_write_bit(w, start + field->place, field->bit);
                    }
                }
                break;
            default:
                if (present) {
                    error = pp_encode_any(field_type, field_value, w, levels - 1);
                }
                if (error == PP_OK && field->place + 1 < info->tail_count) {
                    error = pp_write_end(w, ends + PP_END_SIZE * field->place, ends);
                }
                break;
        }
        if (error != PP_OK) {
            return error;
        }
    }
    return type->fixed_size == PP_VARIABLE_SIZE ? pp_check_u32_len(w, start) : PP_OK;
}

/* Messages */

/** The fields of a message in tag order, both the known ones and the unknown ones. */
typedef struct pp_message_fields {
    const pp_message_info *info;
    const uint8_t *value;
    pp_unknown_fields unknown;
    size_t known_index;
    size_t unknown_index;
} pp_message_fields;

/** A present field of a message. */
typedef struct pp_message_entry {
    uint16_t tag;

    /** The type of the value, or `NULL` for an unknown field. */
    const pp_type *type;

    /** The value, or the `pp_bytes` of an unknown field. */
    const void *value;
} pp_message_entry;

/** Gets the next present field of the `fields`, or returns false when there is none. */
static bool pp_next_message_field(pp_message_fields *fields, pp_message_entry *entry) {
    const pp_message_info *info = fields->info;
    while (fields->known_index < info->count) {
        const pp_message_field *field = &info->fields[fields->known_index];
        const void *base;
        if (pp_option_get(field->type, fields->value + field->offset, &base)) {
            break;
        }
        fields->known_index++;
    }
    bool has_known = fields->known_index < info->count;
    bool has_unknown = fields->unknown_index < fields->unknown.len;
    if (!has_known && !has_unknown) {
        return false;
    }
    const pp_unknown_field *unknown =
        has_unknown ? &fields->unknown.data[fields->unknown_index] : NULL;
    if (has_known && (!has_unknown || info->fields[fields->known_index].tag < unknown->tag)) {
        const pp_message_field *field = &info->fields[fields->known_index++];
        entry->tag = field->tag;
        entry->type = PP_INFO(pp_option_info, field->type)->base;
        pp_option_get(field->type, fields->value + field->offset, &entry->value);
    } else {
        fields->unknown_index++;
        entry->tag = unknown->tag;
        entry->type = NULL;
        entry->value = &unknown->value;
    }
    return true;
}

/** Checks that the `unknown` fields are strictly increasing, and that no tag is known. */
static pp_error pp_check_unknown_fields(const pp_message_info *info, pp_unknown_fields unknown) {
    if (unknown.len > 0 && unknown.data == NULL) {
        return PP_ERROR_NULL;
    }
    for (size_t i = 0; i < unknown.len; i++) {
        uint16_t tag = unknown.data[i].tag;
        if (tag == 0 || (i > 0 && tag <= unknown.data[i - 1].tag) ||
            pp_message_field_of(info, tag) != NULL) {
            return PP_ERROR_INVALID_MESSAGE;
        }
        if (unknown.data[i].value.len > 0 && unknown.data[i].value.data == NULL) {
            return PP_ERROR_NULL;
        }
    }
    return PP_OK;
}

static pp_error pp_encode_message(
    const pp_type *type,
    const void *value,
    pp_writer *w,
    int levels
) {
    if (levels <= 0) {
        return PP_ERROR_NESTED_TOO_DEEP;
    }
    const pp_message_info *info = PP_INFO(pp_message_info, type);
    pp_message_fields fields = {info, value, {NULL, 0}, 0, 0};
    memcpy(&fields.unknown, (const uint8_t *)value + info->unknown_offset, sizeof fields.unknown);
    if (w->checks) {
        pp_error error = pp_check_unknown_fields(info, fields.unknown);
        if (error != PP_OK) {
            return error;
        }
    }
    size_t count = 0;
    uint16_t high_count = 0;
    uint64_t bits = 0;
    pp_message_entry entry;
    pp_message_fields walk = fields;
    while (pp_next_message_field(&walk, &entry)) {
        count++;
        if (entry.tag <= 64) {
            bits |= (uint64_t)1 << (entry.tag - 1);
        } else {
            high_count++;
        }
    }
    if (count == 0) {
        return PP_OK;
    }
    size_t start = w->pos;
    pp_write_u16(w, high_count);
    pp_write_u64(w, bits);
    walk = fields;
    while (pp_next_message_field(&walk, &entry)) {
        if (entry.tag > 64) {
            pp_write_u16(w, entry.tag);
        }
    }
    size_t ends = w->pos;
    pp_write_zeros(w, PP_END_SIZE * (count - 1));
    walk = fields;
    for (size_t index = 0; pp_next_message_field(&walk, &entry); index++) {
        pp_error error = PP_OK;
        if (entry.type != NULL) {
            error = pp_encode_any(entry.type, entry.value, w, levels - 1);
        } else {
            const pp_bytes *bytes = entry.value;
            pp_write(w, bytes->data, bytes->len);
        }
        if (error == PP_OK && index + 1 < count) {
            error = pp_write_end(w, ends + PP_END_SIZE * index, ends);
        }
        if (error != PP_OK) {
            return error;
        }
    }
    return pp_check_u32_len(w, start);
}

/* Variants */

static pp_error pp_encode_variant(
    const pp_type *type,
    const void *value,
    pp_writer *w,
    int levels
) {
    if (levels <= 0) {
        return PP_ERROR_NESTED_TOO_DEEP;
    }
    const pp_variant_info *info = PP_INFO(pp_variant_info, type);
    uint16_t tag;
    memcpy(&tag, value, sizeof tag);
    if (tag == 0) {
        return PP_ERROR_INVALID_VARIANT;
    }
    size_t start = w->pos;
    pp_write_u16(w, tag);
    const void *case_value = (const uint8_t *)value + info->value_offset;
    const pp_variant_case *variant_case = pp_variant_case_of(info, tag);
    if (variant_case != NULL) {
        if (variant_case->type != NULL) {
            pp_error error = pp_encode_any(variant_case->type, case_value, w, levels - 1);
            if (error != PP_OK) {
                return error;
            }
        }
    } else {
        pp_bytes bytes;
        memcpy(&bytes, case_value, sizeof bytes);
        if (bytes.len > 0 && bytes.data == NULL) {
            return PP_ERROR_NULL;
        }
        pp_write(w, bytes.data, bytes.len);
    }
    return pp_check_u32_len(w, start);
}

/* Arrays, Lists and Maps */

/** Writes the `count` `bool` values at the `data`, `stride` bytes apart, as bits. */
static void pp_encode_bits(const uint8_t *data, size_t stride, size_t count, pp_writer *w) {
    size_t len = count / 8 + (count % 8 != 0 ? 1 : 0);
    if (pp_fits(w, w->pos, len)) {
        uint8_t *out = w->buffer + w->pos;
        memset(out, 0, len);
        for (size_t i = 0; i < count; i++) {
            bool b;
            memcpy(&b, data + i * stride, sizeof b);
            if (b) {
                out[i / 8] = (uint8_t)(out[i / 8] | (1U << (i % 8)));
            }
        }
    }
    pp_advance(w, len);
}

/**
 * Encodes the `count` elements at the `data`, `stride` bytes apart, as an array or a list.
 *
 * A list has the count of variable-size elements and of elements with no size, and has its `bool`
 * elements as a bitset.
 */
static pp_error pp_encode_elements(
    const pp_type *element,
    const uint8_t *data,
    size_t stride,
    size_t count,
    bool is_list,
    pp_writer *w,
    int levels
) {
    if (count == 0) {
        return PP_OK;
    }
    if (data == NULL) {
        return PP_ERROR_NULL;
    }
    if (element->kind == PP_KIND_BOOL) {
        pp_encode_bits(data, stride, count, w);
        if (is_list) {
            size_t marker = count % 8;
            if (marker == 0) {
                pp_write_u8(w, 1);
            } else {
                pp_write_bit(w, w->pos - 1, (uint8_t)marker);
            }
        }
        return PP_OK;
    }
    size_t fixed_size = element->fixed_size;
    if (fixed_size != PP_VARIABLE_SIZE && (fixed_size > 0 || !is_list)) {
        for (size_t i = 0; i < count; i++) {
            pp_error error = pp_encode_any(element, data + i * stride, w, levels);
            if (error != PP_OK) {
                return error;
            }
        }
        return PP_OK;
    }
    if (count - 1 > UINT32_MAX / PP_END_SIZE) {
        return PP_ERROR_TOO_LARGE;
    }
    if (is_list) {
        if (count > UINT32_MAX) {
            return PP_ERROR_TOO_LARGE;
        }
        pp_write_u32(w, (uint32_t)count);
    }
    size_t ends = w->pos;
    pp_write_zeros(w, PP_END_SIZE * (count - 1));
    for (size_t i = 0; i < count; i++) {
        pp_error error = pp_encode_any(element, data + i * stride, w, levels);
        if (error == PP_OK && i + 1 < count) {
            error = pp_write_end(w, ends + PP_END_SIZE * i, ends);
        }
        if (error != PP_OK) {
            return error;
        }
    }
    return pp_check_u32_len(w, ends);
}

static pp_error pp_encode_list(const pp_type *type, const void *value, pp_writer *w, int levels) {
    const pp_type *element = PP_INFO(pp_list_info, type)->element;
    pp_list_layout list = pp_list_of(value);
    if (list.len > 0 && list.data == NULL) {
        return PP_ERROR_NULL;
    }
    if (type->kind == PP_KIND_SET && w->checks) {
        pp_error error = pp_check_increasing(
            element,
            list.data,
            element->size,
            list.len,
            levels,
            PP_ERROR_INVALID_SET
        );
        if (error != PP_OK) {
            return error;
        }
    }
    return pp_encode_elements(element, list.data, element->size, list.len, true, w, levels);
}

static pp_error pp_encode_map(const pp_type *type, const void *value, pp_writer *w, int levels) {
    const pp_map_info *info = PP_INFO(pp_map_info, type);
    pp_list_layout map = pp_list_of(value);
    if (map.len == 0) {
        return PP_OK;
    }
    if (map.data == NULL) {
        return PP_ERROR_NULL;
    }
    const uint8_t *entries = map.data;
    if (w->checks) {
        pp_error error = pp_check_increasing(
            info->key,
            entries,
            info->entry_size,
            map.len,
            levels,
            PP_ERROR_INVALID_MAP
        );
        if (error != PP_OK) {
            return error;
        }
    }
    size_t start = w->pos;
    pp_write_zeros(w, 4);
    pp_error error =
        pp_encode_elements(info->key, entries, info->entry_size, map.len, true, w, levels);
    if (error == PP_OK) {
        error = pp_write_end(w, start, start);
    }
    if (error != PP_OK) {
        return error;
    }
    return pp_encode_elements(
        info->value,
        entries + info->value_offset,
        info->entry_size,
        map.len,
        false,
        w,
        levels
    );
}

static pp_error pp_encode_array(const pp_type *type, const void *value, pp_writer *w, int levels) {
    const pp_array_info *info = PP_INFO(pp_array_info, type);
    const pp_type *element = info->element;
    return pp_encode_elements(element, value, element->size, info->len, false, w, levels);
}

/* Options and Boxes */

static pp_error pp_encode_option(const pp_type *type, const void *value, pp_writer *w, int levels) {
    const pp_type *base_type = PP_INFO(pp_option_info, type)->base;
    const void *base;
    bool present = pp_option_get(type, value, &base);
    if (!pp_is_never_zero(base_type)) {
        pp_write_u8(w, present ? 1 : 0);
    }
    if (present) {
        return pp_encode_any(base_type, base, w, levels);
    }
    if (base_type->fixed_size != PP_VARIABLE_SIZE) {
        pp_write_zeros(w, base_type->fixed_size);
    }
    return PP_OK;
}

static pp_error pp_encode_box(const pp_type *type, const void *value, pp_writer *w, int levels) {
    const void *base = pp_pointer_of(value);
    if (base == NULL) {
        return PP_ERROR_NULL;
    }
    return pp_encode_any(PP_INFO(pp_option_info, type)->base, base, w, levels);
}

/* Any */

/** Encodes the `value` of a struct, a message or a variant by walking the info of its `type`. */
static pp_error pp_encode_walk(const pp_type *type, const void *value, pp_writer *w, int levels) {
    switch (type->kind) {
        case PP_KIND_STRUCT:
            return pp_encode_struct(type, value, w, levels);
        case PP_KIND_MESSAGE:
            return pp_encode_message(type, value, w, levels);
        default:
            return pp_encode_variant(type, value, w, levels);
    }
}

/**
 * Encodes the `value` of a struct, a message or a variant with the codec of its `type`.
 *
 * - A writer that doesn't check has room for the value, which was checked.
 * - Else the value is measured first, and written only when all of it fits.
 */
static pp_error pp_encode_codec(const pp_type *type, const void *value, pp_writer *w, int levels) {
    if (!w->checks && w->buffer != NULL) {
        const uint8_t *end = type->codec->write(value, w->buffer + w->pos);
        w->pos = (size_t)(end - w->buffer);
        return PP_OK;
    }
    size_t len = 0;
    pp_error error = type->codec->measure(value, levels, &len);
    if (error == PP_OK && w->buffer != NULL && pp_fits(w, w->pos, len)) {
        type->codec->write(value, w->buffer + w->pos);
    }
    w->pos += len;
    return error;
}

static pp_error pp_encode_any(const pp_type *type, const void *value, pp_writer *w, int levels) {
    switch (type->kind) {
        case PP_KIND_STRUCT:
        case PP_KIND_MESSAGE:
        case PP_KIND_VARIANT:
            if (type->codec != NULL) {
                return pp_encode_codec(type, value, w, levels);
            }
            return pp_encode_walk(type, value, w, levels);
        case PP_KIND_ARRAY:
            return pp_encode_array(type, value, w, levels);
        case PP_KIND_LIST:
        case PP_KIND_SET:
            return pp_encode_list(type, value, w, levels);
        case PP_KIND_MAP:
            return pp_encode_map(type, value, w, levels);
        case PP_KIND_OPTION:
        case PP_KIND_OPTION_BOX:
            return pp_encode_option(type, value, w, levels);
        case PP_KIND_BOX:
            return pp_encode_box(type, value, w, levels);
        default:
            return pp_encode_scalar(type, value, w);
    }
}

pp_error pp_encode_value(
    const pp_type *type,
    const void *value,
    int levels,
    pp_encode_target target,
    size_t *len
) {
    pp_writer w = {
        target.buffer,
        target.buffer == NULL ? 0 : target.capacity,
        0,
        target.checks,
        false,
    };
    pp_error error = pp_encode_any(type, value, &w, levels);
    if (error == PP_OK && w.overflow) {
        return PP_ERROR_TOO_LARGE;
    }
    *len = w.pos;
    return error;
}

/* Generated Code */

pp_error pp_check_string(pp_string value, size_t *len) {
    if (value.len > 0 && value.data == NULL) {
        return PP_ERROR_NULL;
    }
    if (!pp_is_utf8((const uint8_t *)value.data, value.len)) {
        return PP_ERROR_INVALID_UTF8;
    }
    if (value.len > SIZE_MAX - *len) {
        return PP_ERROR_TOO_LARGE;
    }
    *len += value.len;
    return PP_OK;
}

uint8_t *pp_put_bitset(uint8_t *p, pp_bitset value) {
    pp_writer w = {p, SIZE_MAX, 0, false, false};
    (void)pp_encode_bitset(&value, &w);
    return p + w.pos;
}

pp_error pp_measure_value(const pp_type *type, const void *value, int levels, size_t *len) {
    pp_writer w = {NULL, 0, 0, true, false};
    pp_error error = pp_encode_any(type, value, &w, levels);
    if (error == PP_OK) {
        if (w.overflow || w.pos > SIZE_MAX - *len) {
            return PP_ERROR_TOO_LARGE;
        }
        *len += w.pos;
    }
    return error;
}

uint8_t *pp_put_value(const pp_type *type, const void *value, uint8_t *p) {
    pp_writer w = {p, SIZE_MAX, 0, false, false};
    (void)pp_encode_any(type, value, &w, PP_MAX_NESTED_LEVELS);
    return p + w.pos;
}

pp_error pp_walk_measure(const pp_type *type, const void *value, int levels, size_t *len) {
    pp_writer w = {NULL, 0, 0, true, false};
    pp_error error = pp_encode_walk(type, value, &w, levels);
    if (error == PP_OK) {
        if (w.overflow || w.pos > SIZE_MAX - *len) {
            return PP_ERROR_TOO_LARGE;
        }
        *len += w.pos;
    }
    return error;
}

uint8_t *pp_walk_write(const pp_type *type, const void *value, uint8_t *p) {
    pp_writer w = {p, SIZE_MAX, 0, false, false};
    (void)pp_encode_walk(type, value, &w, PP_MAX_NESTED_LEVELS);
    return p + w.pos;
}

/* Public */

pp_error pp_encoded_len(const pp_type *type, const void *value, size_t *len) {
    *len = 0;
    if (type == NULL || value == NULL) {
        return PP_ERROR_NULL;
    }
    pp_encode_target target = {NULL, 0, true};
    return pp_encode_value(type, value, PP_MAX_NESTED_LEVELS, target, len);
}

pp_error pp_encode(
    const pp_type *type,
    const void *value,
    uint8_t *buffer,
    size_t capacity,
    size_t *len
) {
    *len = 0;
    if (type == NULL || value == NULL || (buffer == NULL && capacity > 0)) {
        return PP_ERROR_NULL;
    }
    pp_encode_target target = {buffer, capacity, true};
    pp_error error = pp_encode_value(type, value, PP_MAX_NESTED_LEVELS, target, len);
    if (error == PP_OK && *len > capacity) {
        return PP_ERROR_TOO_SHORT;
    }
    return error;
}

pp_error pp_encode_arena(const pp_type *type, const void *value, pp_arena *arena, pp_bytes *bytes) {
    bytes->data = NULL;
    bytes->len = 0;
    size_t len;
    pp_error error = pp_encoded_len(type, value, &len);
    if (error != PP_OK) {
        return error;
    }
    if (arena == NULL) {
        return PP_ERROR_NULL;
    }
    uint8_t *buffer = pp_arena_alloc(arena, len, 1);
    if (buffer == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    pp_encode_target target = {buffer, len, false};
    error = pp_encode_value(type, value, PP_MAX_NESTED_LEVELS, target, &len);
    if (error == PP_OK) {
        bytes->data = buffer;
        bytes->len = len;
    }
    return error;
}
