#include "pp_internal.h"

#include <stdlib.h>

/* Memory */

/** Gets the buf at the `buf`. */
static pp_buf_layout pp_buf_of(const void *buf) {
    pp_buf_layout layout;
    memcpy(&layout, buf, sizeof layout);
    return layout;
}

/** Sets the buf at the `buf` to the `layout`. */
static void pp_buf_store(void *buf, pp_buf_layout layout) {
    memcpy(buf, &layout, sizeof layout);
}

/**
 * Makes room for `len` bytes in the `buf`, keeping its bytes.
 *
 * The capacity at least doubles, so a buf that keeps growing is copied a few times.
 */
static pp_error pp_buf_reserve(pp_buf_layout *buf, size_t len) {
    if (len <= buf->capacity) {
        return PP_OK;
    }
    size_t capacity = len;
    if (buf->capacity <= SIZE_MAX / 2 && buf->capacity * 2 > len) {
        capacity = buf->capacity * 2;
    }
    uint8_t *data = realloc(buf->data, capacity);
    if (data == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    buf->data = data;
    buf->capacity = capacity;
    return PP_OK;
}

/** Encodes the `value` of the `type` with the `levels` left to the `len` bytes at the `target`. */
static void pp_write_value(
    const pp_type *type,
    const void *value,
    int levels,
    uint8_t *target,
    size_t len
) {
    pp_encode_target writer = {target, len, false};
    (void)pp_encode_value(type, value, levels, writer, &len);
}

/* Bufs */

pp_error pp_buf_copy(const uint8_t *data, size_t len, void *buf) {
    pp_buf_layout copy = {NULL, 0, 0};
    pp_error error = PP_OK;
    if (data == NULL && len > 0) {
        error = PP_ERROR_NULL;
    } else if (len > 0) {
        error = pp_buf_reserve(&copy, len);
        if (error == PP_OK) {
            memcpy(copy.data, data, len);
            copy.len = len;
        }
    }
    pp_buf_store(buf, copy);
    return error;
}

pp_error pp_buf_new(const pp_type *type, const uint8_t *bytes, size_t len, void *buf) {
    pp_error error = pp_validate(type, bytes, len);
    if (error != PP_OK) {
        pp_buf_layout empty = {NULL, 0, 0};
        pp_buf_store(buf, empty);
        return error;
    }
    return pp_buf_copy(bytes, len, buf);
}

pp_error pp_buf_from_value(const pp_type *type, const void *value, void *buf) {
    pp_buf_layout encoded = {NULL, 0, 0};
    pp_buf_store(buf, encoded);
    size_t len;
    pp_error error = pp_encoded_len(type, value, &len);
    if (error == PP_OK) {
        error = pp_buf_reserve(&encoded, len);
    }
    if (error != PP_OK) {
        return error;
    }
    if (encoded.data != NULL) {
        pp_write_value(type, value, PP_MAX_NESTED_LEVELS, encoded.data, len);
        encoded.len = len;
    }
    pp_buf_store(buf, encoded);
    return PP_OK;
}

void pp_buf_free(void *buf) {
    pp_buf_layout layout = pp_buf_of(buf);
    free(layout.data);
    pp_buf_layout empty = {NULL, 0, 0};
    pp_buf_store(buf, empty);
}

/* Structs */

/** Sets or clears the presence bit of the optional `field` of the struct of the `len` `data`. */
static void pp_set_presence(const pp_struct_field *field, uint8_t *data, size_t len, bool present) {
    if (field->presence != PP_PRESENCE_BIT || field->presence_offset >= len) {
        return;
    }
    uint8_t mask = (uint8_t)(1U << field->presence_bit);
    uint8_t *byte = data + field->presence_offset;
    *byte = (uint8_t)(present ? *byte | mask : *byte & ~mask);
}

/** Gets the type of a value of the `type` that is set, which is the value in it for a box. */
static const pp_type *pp_unboxed(const pp_type *type) {
    return type->kind == PP_KIND_BOX ? PP_INFO(pp_option_info, type)->base : type;
}

/** Gets the type of the value of the `field`, inside its option when it is optional. */
static const pp_type *pp_field_base(const pp_struct_field *field) {
    if (field->presence == PP_PRESENCE_REQUIRED) {
        return pp_unboxed(field->type);
    }
    return PP_INFO(pp_option_info, field->type)->base;
}

/**
 * Sets the `field` of an entry of the tail of the struct in the `buf` to the `value`.
 *
 * The entry is written in place after the bytes after it are moved, & the later ends are shifted.
 */
static pp_error pp_set_tail_field(
    const pp_struct_info *info,
    pp_buf_layout *buf,
    const pp_struct_field *field,
    const void *value
) {
    const pp_type *base = pp_field_base(field);
    size_t len = 0;
    if (value != NULL) {
        pp_error error = pp_value_len(base, value, PP_FIELD_LEVELS, &len);
        if (error != PP_OK) {
            return error;
        }
    }
    size_t ends_len = buf->len - info->ends_offset;
    size_t first = info->header_size - info->ends_offset;
    size_t start = first;
    size_t end = ends_len;
    if (buf->data != NULL) {
        const uint8_t *ends = buf->data + info->ends_offset;
        pp_entry_of(ends, ends_len, info->tail_count, first, field->place, &start, &end);
    }
    size_t rest = buf->len - (end - start);
    if (len > UINT32_MAX - rest) {
        return PP_ERROR_TOO_LARGE;
    }
    size_t total = rest + len;
    pp_error error = pp_buf_reserve(buf, total);
    if (error != PP_OK || buf->data == NULL) {
        return error;
    }
    uint8_t *ends = buf->data + info->ends_offset;
    memmove(ends + start + len, ends + end, ends_len - end);
    if (len > 0) {
        pp_write_value(base, value, PP_FIELD_LEVELS, ends + start, len);
    }
    for (size_t i = field->place; i + 1 < info->tail_count; i++) {
        size_t at = info->ends_offset + PP_END_SIZE * i;
        if (at + PP_END_SIZE > total) {
            break;
        }
        pp_put_u32(buf->data + at, (uint32_t)(pp_read_u32(buf->data + at) - (end - start) + len));
    }
    pp_set_presence(field, buf->data, total, value != NULL);
    buf->len = total;
    return PP_OK;
}

pp_error pp_buf_set_struct_field(const pp_type *type, void *buf, size_t index, const void *value) {
    if (type->kind != PP_KIND_STRUCT || index >= PP_INFO(pp_struct_info, type)->count) {
        return PP_ERROR_NULL;
    }
    const pp_struct_info *info = PP_INFO(pp_struct_info, type);
    const pp_struct_field *field = &info->fields[index];
    pp_buf_layout layout = pp_buf_of(buf);
    if (layout.len < info->header_size) {
        return PP_ERROR_NULL;
    }
    if (field->layout != PP_FIELD_TAIL) {
        return pp_mut_set_struct_field(type, layout.data, layout.len, index, value);
    }
    if (value == NULL && field->presence == PP_PRESENCE_REQUIRED) {
        return PP_ERROR_NULL;
    }
    pp_error error = pp_set_tail_field(info, &layout, field, value);
    pp_buf_store(buf, layout);
    return error;
}

/* Messages */

/** A field of a message to write: its tag, & its value or the bytes it keeps. */
typedef struct pp_field_source {
    uint16_t tag;
    pp_bytes bytes;
    const pp_type *type;
    const void *value;
} pp_field_source;

/** The fields of a message to write, with the length of the message. */
typedef struct pp_field_sources {
    pp_field_source *data;
    size_t len;
    size_t high_count;
    size_t values_len;
} pp_field_sources;

/** Adds the `field` to the `fields`, which have room for it. */
static void pp_add_source(pp_field_sources *fields, pp_field_source field) {
    fields->data[fields->len++] = field;
    fields->high_count += field.tag > 64 ? 1 : 0;
    fields->values_len += field.bytes.len;
}

/** Writes the message of the `fields`, in tag order, to new bytes of the `len` for the `buf`. */
static pp_error pp_write_message(const pp_field_sources *fields, size_t len, pp_buf_layout *buf) {
    uint8_t *p = malloc(len);
    if (p == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    uint64_t bits = 0;
    size_t high_count = 0;
    for (size_t i = 0; i < fields->len; i++) {
        uint16_t tag = fields->data[i].tag;
        if (tag <= 64) {
            bits |= (uint64_t)1 << (tag - 1);
        } else {
            pp_put_u16(p + 10 + 2 * high_count++, tag);
        }
    }
    pp_put_u16(p, (uint16_t)high_count);
    pp_put_u64(p + 2, bits);
    size_t ends = 10 + 2 * high_count;
    size_t pos = ends + PP_END_SIZE * (fields->len - 1);
    for (size_t i = 0; i < fields->len; i++) {
        const pp_field_source *field = &fields->data[i];
        if (field->value != NULL) {
            pp_write_value(field->type, field->value, PP_FIELD_LEVELS, p + pos, field->bytes.len);
        } else if (field->bytes.len > 0) {
            memcpy(p + pos, field->bytes.data, field->bytes.len);
        }
        pos += field->bytes.len;
        if (i + 1 < fields->len) {
            pp_put_u32(p + ends + PP_END_SIZE * i, (uint32_t)(pos - ends));
        }
    }
    free(buf->data);
    buf->data = p;
    buf->len = len;
    buf->capacity = len;
    return PP_OK;
}

/**
 * Gets the fields of the message in the `buf` with the field of the `source` in its place.
 *
 * The `fields` have room for every field of the message & one more.
 */
static void pp_merge_sources(
    pp_buf_layout buf,
    const pp_field_source *source,
    pp_field_sources *fields
) {
    size_t count = pp_ref_message_len(buf.data, buf.len);
    bool is_added = source->value == NULL;
    for (size_t i = 0; i < count; i++) {
        pp_unknown_field field = pp_ref_message_field_at(buf.data, buf.len, i);
        if (!is_added && field.tag >= source->tag) {
            pp_add_source(fields, *source);
            is_added = true;
        }
        if (field.tag != source->tag) {
            pp_field_source kept = {field.tag, field.value, NULL, NULL};
            pp_add_source(fields, kept);
        }
    }
    if (!is_added) {
        pp_add_source(fields, *source);
    }
}

pp_error pp_buf_set_message_field(const pp_type *type, void *buf, uint16_t tag, const void *value) {
    const pp_message_field *known = NULL;
    if (type->kind == PP_KIND_MESSAGE) {
        known = pp_message_field_of(PP_INFO(pp_message_info, type), tag);
    }
    if (known == NULL) {
        return PP_ERROR_INVALID_MESSAGE;
    }
    const pp_type *base = PP_INFO(pp_option_info, known->type)->base;
    pp_field_source source = {tag, {NULL, 0}, base, value};
    if (value != NULL) {
        pp_error error = pp_value_len(base, value, PP_FIELD_LEVELS, &source.bytes.len);
        if (error != PP_OK) {
            return error;
        }
    }
    pp_buf_layout layout = pp_buf_of(buf);
    pp_bytes old = {NULL, 0};
    bool is_present = pp_ref_message_find(layout.data, layout.len, tag, &old);
    if (is_present && value != NULL && old.len == source.bytes.len && layout.data != NULL) {
        size_t offset = (size_t)(old.data - layout.data);
        pp_write_value(base, value, PP_FIELD_LEVELS, layout.data + offset, old.len);
        return PP_OK;
    }
    size_t room = pp_ref_message_len(layout.data, layout.len) + 1;
    pp_field_sources fields = {malloc(sizeof(pp_field_source) * room), 0, 0, 0};
    if (fields.data == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    pp_merge_sources(layout, &source, &fields);
    pp_error error = PP_OK;
    if (fields.len == 0) {
        layout.len = 0;
    } else {
        size_t len = 10 + 2 * fields.high_count + PP_END_SIZE * (fields.len - 1);
        if (fields.values_len > UINT32_MAX - len) {
            error = PP_ERROR_TOO_LARGE;
        } else {
            error = pp_write_message(&fields, len + fields.values_len, &layout);
        }
    }
    free(fields.data);
    pp_buf_store(buf, layout);
    return error;
}

/* Variants */

pp_error pp_buf_set_variant_case(const pp_type *type, void *buf, uint16_t tag, const void *value) {
    const pp_variant_case *variant_case = NULL;
    if (type->kind == PP_KIND_VARIANT) {
        variant_case = pp_variant_case_of(PP_INFO(pp_variant_info, type), tag);
    }
    if (variant_case == NULL) {
        return PP_ERROR_INVALID_VARIANT;
    }
    size_t len = 0;
    const pp_type *case_type = variant_case->type == NULL ? NULL : pp_unboxed(variant_case->type);
    if (case_type != NULL) {
        if (value == NULL) {
            return PP_ERROR_NULL;
        }
        pp_error error = pp_value_len(case_type, value, PP_FIELD_LEVELS, &len);
        if (error != PP_OK) {
            return error;
        }
    }
    if (len > UINT32_MAX - 2) {
        return PP_ERROR_TOO_LARGE;
    }
    pp_buf_layout layout = pp_buf_of(buf);
    pp_error error = pp_buf_reserve(&layout, 2 + len);
    if (error == PP_OK && layout.data != NULL) {
        pp_put_u16(layout.data, tag);
        if (len > 0) {
            pp_write_value(case_type, value, PP_FIELD_LEVELS, layout.data + 2, len);
        }
        layout.len = 2 + len;
    }
    pp_buf_store(buf, layout);
    return error;
}

/* Muts */

pp_error pp_mut_new(const pp_type *type, uint8_t *bytes, size_t len, void *mut) {
    pp_error error = PP_ERROR_NULL;
    if (type != NULL && type->kind == PP_KIND_STRUCT) {
        error = pp_validate(type, bytes, len);
    }
    pp_mut_layout valid = {NULL, 0};
    if (error == PP_OK) {
        valid.data = bytes;
        valid.len = len;
    }
    memcpy(mut, &valid, sizeof valid);
    return error;
}

pp_error pp_mut_set_struct_field(
    const pp_type *type,
    uint8_t *data,
    size_t len,
    size_t index,
    const void *value
) {
    if (type->kind != PP_KIND_STRUCT || index >= PP_INFO(pp_struct_info, type)->count) {
        return PP_ERROR_NULL;
    }
    const pp_struct_info *info = PP_INFO(pp_struct_info, type);
    const pp_struct_field *field = &info->fields[index];
    if (field->layout == PP_FIELD_TAIL) {
        return PP_ERROR_TOO_LARGE;
    }
    if ((value == NULL && field->presence == PP_PRESENCE_REQUIRED) || len < info->header_size) {
        return PP_ERROR_NULL;
    }
    const pp_type *base = pp_field_base(field);
    size_t size = 0;
    if (value != NULL && field->layout == PP_FIELD_BYTES) {
        pp_error error = pp_value_len(base, value, PP_FIELD_LEVELS, &size);
        if (error != PP_OK) {
            return error;
        }
    }
    if (data == NULL) {
        return len == 0 ? PP_OK : PP_ERROR_NULL;
    }
    if (field->layout == PP_FIELD_BIT) {
        bool b = false;
        if (value != NULL) {
            memcpy(&b, value, sizeof b);
        }
        uint8_t mask = (uint8_t)(1U << field->bit);
        uint8_t *byte = data + field->place;
        *byte = (uint8_t)(b ? *byte | mask : *byte & ~mask);
    } else if (value == NULL) {
        memset(data + field->place, 0, base->fixed_size);
    } else if (size > 0) {
        pp_write_value(base, value, PP_FIELD_LEVELS, data + field->place, size);
    }
    pp_set_presence(field, data, len, value != NULL);
    return PP_OK;
}
