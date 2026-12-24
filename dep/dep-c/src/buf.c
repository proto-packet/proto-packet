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

/* Encoded Values */

/** The most bytes of an encoded value that are kept on the stack. */
#define PP_STACK_VALUE_SIZE 256

/** The encoding of a value, before it is written to a buf. */
typedef struct pp_encoded_value {
    uint8_t stack[PP_STACK_VALUE_SIZE];
    uint8_t *data;
    size_t len;
} pp_encoded_value;

/**
 * Encodes the `value` of the `type`, or no bytes when it is `NULL`.
 *
 * - The value can be from the bytes of a buf, so it is encoded before any of them change.
 * - It is freed with `pp_encoded_value_free`, even when this fails.
 */
static pp_error pp_encode_field_value(
    const pp_type *type,
    const void *value,
    pp_encoded_value *encoded
) {
    encoded->data = encoded->stack;
    encoded->len = 0;
    if (value == NULL) {
        return PP_OK;
    }
    size_t len = 0;
    pp_error error = pp_value_len(type, value, PP_FIELD_LEVELS, &len);
    if (error != PP_OK) {
        return error;
    }
    if (len > PP_STACK_VALUE_SIZE) {
        encoded->data = malloc(len);
        if (encoded->data == NULL) {
            return PP_ERROR_OUT_OF_MEMORY;
        }
    }
    pp_write_value(type, value, PP_FIELD_LEVELS, encoded->data, len);
    encoded->len = len;
    return PP_OK;
}

/** Frees the `encoded` value. */
static void pp_encoded_value_free(pp_encoded_value *encoded) {
    if (encoded->data != encoded->stack) {
        free(encoded->data);
    }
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

/**
 * Sets the `field` of an entry of the tail of the struct in the `buf` to the `value`.
 *
 * The entry is written in place after the bytes after it are moved, and the later ends are shifted.
 */
static pp_error pp_set_tail_field(
    const pp_struct_info *info,
    pp_buf_layout *buf,
    const pp_struct_field *field,
    pp_bytes value,
    bool is_present
) {
    size_t ends_len = buf->len - info->ends_offset;
    size_t first = info->header_size - info->ends_offset;
    size_t start = first;
    size_t end = ends_len;
    if (buf->data != NULL) {
        const uint8_t *ends = buf->data + info->ends_offset;
        pp_entry_of(ends, ends_len, info->tail_count, first, field->place, &start, &end);
    }
    size_t rest = buf->len - (end - start);
    if (value.len > UINT32_MAX - rest) {
        return PP_ERROR_TOO_LARGE;
    }
    size_t total = rest + value.len;
    pp_error error = pp_buf_reserve(buf, total);
    if (error != PP_OK || buf->data == NULL) {
        return error;
    }
    uint8_t *ends = buf->data + info->ends_offset;
    memmove(ends + start + value.len, ends + end, ends_len - end);
    if (value.len > 0) {
        memcpy(ends + start, value.data, value.len);
    }
    for (size_t i = field->place; i + 1 < info->tail_count; i++) {
        size_t at = info->ends_offset + PP_END_SIZE * i;
        if (at + PP_END_SIZE > total) {
            break;
        }
        uint32_t shifted = (uint32_t)(pp_read_u32(buf->data + at) - (end - start) + value.len);
        pp_put_u32(buf->data + at, shifted);
    }
    pp_set_presence(field, buf->data, total, is_present);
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
    pp_encoded_value encoded;
    pp_error error = pp_encode_field_value(pp_field_base(field), value, &encoded);
    if (error == PP_OK) {
        pp_bytes bytes = {encoded.data, encoded.len};
        error = pp_set_tail_field(info, &layout, field, bytes, value != NULL);
        pp_buf_store(buf, layout);
    }
    pp_encoded_value_free(&encoded);
    return error;
}

/* Messages */

/** A field of a message to write: its tag, and its value or the bytes it keeps. */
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
    bool overflow;
} pp_field_sources;

/** Adds the `field` to the `fields`, which have room for it. */
static void pp_add_source(pp_field_sources *fields, pp_field_source field) {
    fields->data[fields->len++] = field;
    fields->high_count += field.tag > 64 ? 1 : 0;
    if (field.bytes.len > SIZE_MAX - fields->values_len) {
        fields->overflow = true;
    } else {
        fields->values_len += field.bytes.len;
    }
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
 * The `fields` have room for every field of the message and one more.
 */
static void pp_merge_sources(
    pp_buf_layout buf,
    const pp_field_source *source,
    pp_field_sources *fields
) {
    size_t count = pp_ref_message_len(buf.data, buf.len);
    bool is_added = false;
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
    if (value == NULL) {
        (void)pp_buf_remove_message_field(type, buf, tag);
        return PP_OK;
    }
    const pp_type *base = PP_INFO(pp_option_info, known->type)->base;
    pp_field_source source = {tag, {NULL, 0}, base, value};
    pp_error error = pp_value_len(base, value, PP_FIELD_LEVELS, &source.bytes.len);
    if (error != PP_OK) {
        return error;
    }
    pp_buf_layout layout = pp_buf_of(buf);
    pp_bytes old = {NULL, 0};
    bool is_present = pp_ref_message_find(layout.data, layout.len, tag, &old);
    if (is_present && old.len == source.bytes.len && layout.data != NULL) {
        pp_encoded_value encoded;
        error = pp_encode_field_value(base, value, &encoded);
        if (error == PP_OK && encoded.len > 0) {
            memcpy(layout.data + (old.data - layout.data), encoded.data, encoded.len);
        }
        pp_encoded_value_free(&encoded);
        return error;
    }
    size_t room = pp_ref_message_len(layout.data, layout.len) + 1;
    pp_field_sources fields = {malloc(sizeof(pp_field_source) * room), 0, 0, 0, false};
    if (fields.data == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    pp_merge_sources(layout, &source, &fields);
    if (fields.overflow || fields.len > UINT16_MAX) {
        error = PP_ERROR_TOO_LARGE;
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

/**
 * Removes the field with the `tag` from the message in the `buf`, or the ones the `known` info
 * doesn't have when it isn't `NULL`.
 *
 * - The fields that are kept are moved together after the old ends, which are read as it goes.
 * - They are then moved to the end of the shorter header, after their ends.
 */
static void pp_remove_fields(void *buf, const pp_message_info *known, uint16_t tag) {
    pp_buf_layout layout = pp_buf_of(buf);
    size_t count = pp_ref_message_len(layout.data, layout.len);
    if (count == 0) {
        return;
    }
    uint8_t *tags = layout.data + 10;
    uint8_t *old_ends = tags + 2 * (size_t)pp_read_u16(layout.data);
    size_t old_first = PP_END_SIZE * (count - 1);
    uint64_t bits = 0;
    uint16_t high_count = 0;
    size_t kept = 0;
    size_t pos = old_first;
    for (size_t i = 0; i < count; i++) {
        pp_unknown_field field = pp_ref_message_field_at(layout.data, layout.len, i);
        if (known == NULL ? field.tag == tag : pp_message_field_of(known, field.tag) == NULL) {
            continue;
        }
        if (field.tag <= 64) {
            bits |= (uint64_t)1 << (field.tag - 1);
        } else {
            pp_put_u16(tags + 2 * (size_t)high_count++, field.tag);
        }
        if (kept < i) {
            memmove(old_ends + pos, field.value.data, field.value.len);
        }
        pos += field.value.len;
        if (i + 1 < count) {
            pp_put_u32(old_ends + PP_END_SIZE * kept, (uint32_t)pos);
        }
        kept++;
    }
    if (kept == 0) {
        layout.len = 0;
    } else if (kept < count) {
        uint8_t *ends = tags + 2 * (size_t)high_count;
        size_t first = PP_END_SIZE * (kept - 1);
        for (size_t i = 0; i < first; i += PP_END_SIZE) {
            size_t end = pp_read_u32(old_ends + i) - (old_first - first);
            pp_put_u32(ends + i, (uint32_t)end);
        }
        memmove(ends + first, old_ends + old_first, pos - old_first);
        pp_put_u16(layout.data, high_count);
        pp_put_u64(layout.data + 2, bits);
        layout.len = (size_t)(ends - layout.data) + first + (pos - old_first);
    }
    pp_buf_store(buf, layout);
}

bool pp_buf_remove_message_field(const pp_type *type, void *buf, uint16_t tag) {
    pp_buf_layout layout = pp_buf_of(buf);
    pp_bytes value;
    if (type->kind != PP_KIND_MESSAGE ||
        !pp_ref_message_find(layout.data, layout.len, tag, &value)) {
        return false;
    }
    pp_remove_fields(buf, NULL, tag);
    return true;
}

void pp_buf_remove_unknown_fields(const pp_type *type, void *buf) {
    if (type->kind == PP_KIND_MESSAGE) {
        pp_remove_fields(buf, PP_INFO(pp_message_info, type), 0);
    }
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
    const pp_type *case_type = variant_case->type == NULL ? NULL : pp_unboxed(variant_case->type);
    if (case_type != NULL && value == NULL) {
        return PP_ERROR_NULL;
    }
    pp_encoded_value encoded;
    pp_error error = pp_encode_field_value(case_type, case_type == NULL ? NULL : value, &encoded);
    if (error == PP_OK && encoded.len > UINT32_MAX - 2) {
        error = PP_ERROR_TOO_LARGE;
    }
    if (error == PP_OK) {
        pp_buf_layout layout = pp_buf_of(buf);
        error = pp_buf_reserve(&layout, 2 + encoded.len);
        if (error == PP_OK && layout.data != NULL) {
            pp_put_u16(layout.data, tag);
            if (encoded.len > 0) {
                memcpy(layout.data + 2, encoded.data, encoded.len);
            }
            layout.len = 2 + encoded.len;
        }
        pp_buf_store(buf, layout);
    }
    pp_encoded_value_free(&encoded);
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

/**
 * Gets the array `field` in the header of the struct of the `type`.
 *
 * Gets `NULL` when the field isn't one, and sets the `error` of why.
 */
static const pp_struct_field *pp_header_array(const pp_type *type, size_t field, pp_error *error) {
    *error = PP_ERROR_NULL;
    if (type->kind != PP_KIND_STRUCT || field >= PP_INFO(pp_struct_info, type)->count) {
        return NULL;
    }
    const pp_struct_field *array = &PP_INFO(pp_struct_info, type)->fields[field];
    if (array->layout == PP_FIELD_TAIL) {
        *error = PP_ERROR_TOO_LARGE;
        return NULL;
    }
    return pp_field_base(array)->kind == PP_KIND_ARRAY ? array : NULL;
}

/** Checks the `index` of an element of the `array` type and its C `value`, and gets its `size`. */
static pp_error pp_check_element(
    const pp_type *array,
    size_t index,
    const void *value,
    size_t *size
) {
    const pp_array_info *info = PP_INFO(pp_array_info, array);
    if (index >= info->len) {
        return PP_ERROR_INDEX_OUT_OF_RANGE;
    }
    if (value == NULL) {
        return PP_ERROR_NULL;
    }
    return pp_value_len(info->element, value, PP_FIELD_LEVELS, size);
}

pp_error pp_mut_set_element(
    const pp_type *type,
    uint8_t *data,
    size_t len,
    size_t field,
    size_t index,
    const void *value
) {
    pp_error error;
    const pp_struct_field *array = pp_header_array(type, field, &error);
    if (array == NULL) {
        return error;
    }
    if (len < PP_INFO(pp_struct_info, type)->header_size) {
        return PP_ERROR_NULL;
    }
    bool is_absent = array->presence == PP_PRESENCE_BIT && data != NULL &&
        !pp_bit(data, array->presence_offset, array->presence_bit);
    if (is_absent) {
        return PP_ERROR_INDEX_OUT_OF_RANGE;
    }
    const pp_type *base = pp_field_base(array);
    size_t size = 0;
    error = pp_check_element(base, index, value, &size);
    if (error != PP_OK || data == NULL) {
        return error;
    }
    const pp_type *element = PP_INFO(pp_array_info, base)->element;
    if (element->kind == PP_KIND_BOOL) {
        bool b;
        memcpy(&b, value, sizeof b);
        uint8_t mask = (uint8_t)(1U << (index % 8));
        uint8_t *byte = data + array->place + index / 8;
        *byte = (uint8_t)(b ? *byte | mask : *byte & ~mask);
    } else if (size > 0) {
        pp_write_value(element, value, PP_FIELD_LEVELS, data + array->place + index * size, size);
    }
    return PP_OK;
}

/* View Muts */

pp_error pp_view_mut_set_struct_field(
    const pp_type *type,
    void *native,
    uint8_t *data,
    size_t len,
    size_t index,
    const void *value
) {
    if (native == NULL) {
        return pp_mut_set_struct_field(type, data, len, index, value);
    }
    if (type->kind != PP_KIND_STRUCT || index >= PP_INFO(pp_struct_info, type)->count) {
        return PP_ERROR_NULL;
    }
    const pp_struct_field *field = &PP_INFO(pp_struct_info, type)->fields[index];
    if (field->layout == PP_FIELD_TAIL) {
        return PP_ERROR_TOO_LARGE;
    }
    if (value == NULL && field->presence == PP_PRESENCE_REQUIRED) {
        return PP_ERROR_NULL;
    }
    size_t size;
    if (value != NULL) {
        pp_error error = pp_value_len(pp_field_base(field), value, PP_FIELD_LEVELS, &size);
        if (error != PP_OK) {
            return error;
        }
    }
    uint8_t *member = (uint8_t *)native + field->offset;
    pp_kind kind = field->type->kind;
    if (kind == PP_KIND_OPTION) {
        const pp_option_info *option = PP_INFO(pp_option_info, field->type);
        bool present = value != NULL;
        memset(member, 0, field->type->size);
        memcpy(member, &present, sizeof present);
        if (present) {
            memcpy(member + option->value_offset, value, option->base->size);
        }
    } else if (kind == PP_KIND_OPTION_BOX || kind == PP_KIND_BOX) {
        memcpy(member, (const void *)&value, sizeof value);
    } else if (value != NULL) {
        memcpy(member, value, field->type->size);
    }
    return PP_OK;
}

/** Gets the elements of the array `field` of the `native` struct, or `NULL` when it is absent. */
static uint8_t *pp_native_array(const pp_struct_field *field, void *native) {
    uint8_t *member = (uint8_t *)native + field->offset;
    switch (field->type->kind) {
        case PP_KIND_OPTION: {
            bool present;
            memcpy(&present, member, sizeof present);
            return present ? member + PP_INFO(pp_option_info, field->type)->value_offset : NULL;
        }
        case PP_KIND_OPTION_BOX:
        case PP_KIND_BOX:
            return pp_pointer_of(member);
        default:
            return member;
    }
}

pp_error pp_view_mut_set_element(
    const pp_type *type,
    void *native,
    uint8_t *data,
    size_t len,
    size_t field,
    size_t index,
    const void *value
) {
    if (native == NULL) {
        return pp_mut_set_element(type, data, len, field, index, value);
    }
    pp_error error;
    const pp_struct_field *array = pp_header_array(type, field, &error);
    if (array == NULL) {
        return error;
    }
    uint8_t *elements = pp_native_array(array, native);
    if (elements == NULL) {
        return PP_ERROR_INDEX_OUT_OF_RANGE;
    }
    const pp_type *base = pp_field_base(array);
    size_t size;
    error = pp_check_element(base, index, value, &size);
    if (error == PP_OK) {
        const pp_type *element = PP_INFO(pp_array_info, base)->element;
        memcpy(elements + index * element->size, value, element->size);
    }
    return error;
}
