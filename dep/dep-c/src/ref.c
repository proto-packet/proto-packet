#include "pp_internal.h"

#include <stdlib.h>

const uint8_t pp_bit_bytes[2] = {0, 1};

/** The most bytes of a key that `pp_ref_find` encodes on the stack. */
#define PP_KEY_STACK_SIZE 64

/* Slices */

bool pp_struct_slice(
    const pp_struct_info *info,
    pp_bytes value,
    const pp_struct_field *field,
    pp_bytes *slice
) {
    const uint8_t *p = value.data;
    const pp_type *base = field->type;
    if (field->presence != PP_PRESENCE_REQUIRED) {
        base = PP_INFO(pp_option_info, field->type)->base;
    }
    if (field->layout == PP_FIELD_TAIL) {
        const uint8_t *ends = p + info->ends_offset;
        size_t first = info->header_size - info->ends_offset;
        size_t start;
        size_t end;
        pp_entry_of(
            ends,
            value.len - info->ends_offset,
            info->tail_count,
            first,
            field->place,
            &start,
            &end
        );
        slice->data = ends + start;
        slice->len = end - start;
    } else if (field->layout == PP_FIELD_BIT) {
        slice->data = &pp_bit_bytes[pp_bit(p, field->place, field->bit)];
        slice->len = 1;
    } else {
        slice->data = p + field->place;
        slice->len = base->fixed_size;
    }
    switch (field->presence) {
        case PP_PRESENCE_REQUIRED:
            return true;
        case PP_PRESENCE_BIT:
            return pp_bit(p, field->presence_offset, field->presence_bit);
        case PP_PRESENCE_ZERO:
            return !pp_is_zeros(slice->data, slice->len);
        default:
            return slice->len > 0;
    }
}

pp_bytes pp_element_slice(
    const pp_type *element,
    pp_bytes value,
    size_t count,
    bool is_list,
    size_t index
) {
    pp_bytes slice = {value.data, 0};
    if (element->kind == PP_KIND_BOOL) {
        slice.data = &pp_bit_bytes[pp_bit(value.data, index / 8, (uint8_t)(index % 8))];
        slice.len = 1;
        return slice;
    }
    size_t fixed_size = element->fixed_size;
    if (fixed_size != PP_VARIABLE_SIZE && (fixed_size > 0 || !is_list)) {
        slice.data += index * fixed_size;
        slice.len = fixed_size;
        return slice;
    }
    const uint8_t *p = value.data;
    size_t n = value.len;
    if (is_list) {
        p += 4;
        n -= 4;
    }
    size_t start;
    size_t end;
    pp_entry_of(p, n, count, PP_END_SIZE * (count - 1), index, &start, &end);
    slice.data = p + start;
    slice.len = end - start;
    return slice;
}

bool pp_option_slice(const pp_type *type, pp_bytes value, pp_bytes *base) {
    const pp_type *base_type = PP_INFO(pp_option_info, type)->base;
    *base = value;
    if (pp_is_never_zero(base_type)) {
        return value.len > 0 &&
            !(base_type->kind == PP_KIND_ENUM && pp_is_zeros(value.data, value.len));
    }
    base->data++;
    base->len--;
    return value.data[0] == 1;
}

pp_bytes pp_map_keys(pp_bytes value, pp_bytes *values) {
    pp_bytes keys = {value.data, 0};
    *values = keys;
    if (value.len > 0) {
        size_t keys_end = pp_read_u32(value.data);
        keys.data += 4;
        keys.len = keys_end - 4;
        values->data += keys_end;
        values->len = value.len - keys_end;
    }
    return keys;
}

/** Gets the number of elements of the valid encoded `list` of the `element` type. */
static size_t pp_list_len(const pp_type *element, pp_bytes list) {
    size_t count = 0;
    (void)pp_list_count(element, list.data, list.len, &count);
    return count;
}

/* Scalars */

void pp_read_scalar(const pp_type *type, pp_bytes value, void *out) {
    const uint8_t *p = value.data;
    switch (type->kind) {
        case PP_KIND_BOOL: {
            bool b = p[0] == 1;
            memcpy(out, &b, sizeof b);
            return;
        }
        case PP_KIND_U8:
        case PP_KIND_I8:
        case PP_KIND_P8:
            memcpy(out, p, 1);
            return;
        case PP_KIND_U16:
        case PP_KIND_I16:
        case PP_KIND_ENUM:
        case PP_KIND_F16:
        case PP_KIND_P16: {
            uint16_t v = pp_read_u16(p);
            memcpy(out, &v, sizeof v);
            return;
        }
        case PP_KIND_U32:
        case PP_KIND_I32:
        case PP_KIND_CHAR:
        case PP_KIND_DATE:
        case PP_KIND_F32:
        case PP_KIND_P32: {
            uint32_t v = pp_read_u32(p);
            memcpy(out, &v, sizeof v);
            return;
        }
        case PP_KIND_U64:
        case PP_KIND_I64:
        case PP_KIND_F64:
        case PP_KIND_MILLITIME:
        case PP_KIND_MICROTIME:
        case PP_KIND_NANOTIME:
        case PP_KIND_DURATION:
        case PP_KIND_TIMEOFDAY:
        case PP_KIND_FIXED64: {
            uint64_t v = pp_read_u64(p);
            memcpy(out, &v, sizeof v);
            return;
        }
        case PP_KIND_U128:
        case PP_KIND_F128: {
            pp_u128 v = {pp_read_u64(p), pp_read_u64(p + 8)};
            memcpy(out, &v, sizeof v);
            return;
        }
        case PP_KIND_I128:
        case PP_KIND_FIXED128: {
            uint64_t high = pp_read_u64(p + 8);
            int64_t signed_high;
            memcpy(&signed_high, &high, sizeof signed_high);
            pp_i128 v = {pp_read_u64(p), signed_high};
            memcpy(out, &v, sizeof v);
            return;
        }
        case PP_KIND_UUID:
            memcpy(out, p, 16);
            return;
        case PP_KIND_STRING: {
            pp_string string = {(const char *)p, value.len};
            memcpy(out, &string, sizeof string);
            return;
        }
        case PP_KIND_BIGINT: {
            pp_bigint bigint = {p, value.len};
            memcpy(out, &bigint, sizeof bigint);
            return;
        }
        case PP_KIND_BITSET: {
            pp_bitset bitset = {NULL, 0};
            (void)pp_bitset_len(p, value.len, &bitset.len);
            bitset.bits = bitset.len == 0 ? NULL : p;
            memcpy(out, &bitset, sizeof bitset);
            return;
        }
        default:
            return;
    }
}

/* Views */

/** Reads the view of the valid encoded `value` of the `type` to the `view`, which is zeros. */
static void pp_read_view(const pp_type *type, pp_bytes value, uint8_t *view) {
    switch (type->kind) {
        case PP_KIND_STRUCT:
        case PP_KIND_MESSAGE:
        case PP_KIND_VARIANT:
        case PP_KIND_ARRAY:
        case PP_KIND_LIST:
        case PP_KIND_SET:
        case PP_KIND_MAP:
            memcpy(view, &value, sizeof value);
            return;
        case PP_KIND_OPTION:
        case PP_KIND_OPTION_BOX: {
            const pp_option_info *info = PP_INFO(pp_option_info, type);
            pp_bytes base;
            bool present = pp_option_slice(type, value, &base);
            memcpy(view, &present, sizeof present);
            if (present) {
                pp_read_view(info->base, base, view + info->view_offset);
            }
            return;
        }
        case PP_KIND_BOX:
            pp_read_view(PP_INFO(pp_option_info, type)->base, value, view);
            return;
        default:
            pp_read_scalar(type, value, view);
            return;
    }
}

/**
 * Reads the view of an option of the `type` to the `view` of the `size`: its presence and its
 * value.
 *
 * The `slice` is the bytes of the value, without the presence.
 */
static void pp_read_option_view(
    const pp_type *type,
    bool present,
    pp_bytes slice,
    void *view,
    size_t size
) {
    memset(view, 0, size);
    memcpy(view, &present, sizeof present);
    if (present) {
        const pp_option_info *info = PP_INFO(pp_option_info, type);
        pp_read_view(info->base, slice, (uint8_t *)view + info->view_offset);
    }
}

/* Refs */

pp_error pp_ref_new(const pp_type *type, const uint8_t *bytes, size_t len, void *ref) {
    pp_bytes valid = {NULL, 0};
    pp_error error = pp_validate(type, bytes, len);
    if (error == PP_OK) {
        valid.data = bytes;
        valid.len = len;
    }
    if (ref != NULL) {
        memcpy(ref, &valid, sizeof valid);
    }
    return ref == NULL ? PP_ERROR_NULL : error;
}

pp_error pp_ref_encode(
    const uint8_t *data,
    size_t len,
    uint8_t *buffer,
    size_t capacity,
    size_t *written
) {
    *written = len;
    if (len > capacity) {
        return PP_ERROR_TOO_SHORT;
    }
    if (len > 0) {
        memcpy(buffer, data, len);
    }
    return PP_OK;
}

void pp_ref_struct_field(
    const pp_type *type,
    const uint8_t *data,
    size_t len,
    size_t index,
    void *view,
    size_t size
) {
    memset(view, 0, size);
    const pp_struct_info *info = PP_INFO(pp_struct_info, type);
    if (data == NULL || index >= info->count) {
        return;
    }
    const pp_struct_field *field = &info->fields[index];
    pp_bytes value = {data, len};
    pp_bytes slice;
    bool present = pp_struct_slice(info, value, field, &slice);
    if (field->presence == PP_PRESENCE_REQUIRED) {
        pp_read_view(field->type, slice, view);
    } else {
        pp_read_option_view(field->type, present, slice, view, size);
    }
}

/** Gets the tag of the field `index` of the `count` fields of a valid message `p` with `bits`. */
static uint16_t pp_message_tag_at(const uint8_t *p, uint64_t bits, size_t index) {
    size_t low_count = pp_count_bits(bits);
    if (index >= low_count) {
        return pp_read_u16(p + 10 + 2 * (index - low_count));
    }
    for (size_t i = 0; i < index; i++) {
        bits &= bits - 1;
    }
    uint16_t tag = 1;
    while ((bits & 1) == 0) {
        bits >>= 1;
        tag++;
    }
    return tag;
}

/** Gets the bytes of the field `index` of the `count` fields of the valid message `value`. */
static pp_bytes pp_message_slice_at(pp_bytes value, size_t count, size_t index) {
    size_t ends_offset = 10 + 2 * (size_t)pp_read_u16(value.data);
    const uint8_t *ends = value.data + ends_offset;
    size_t start;
    size_t end;
    pp_entry_of(
        ends,
        value.len - ends_offset,
        count,
        PP_END_SIZE * (count - 1),
        index,
        &start,
        &end
    );
    pp_bytes slice = {ends + start, end - start};
    return slice;
}

/** Finds the index of the field with the `tag` in the valid message `value`. */
static bool pp_message_index(pp_bytes value, uint16_t tag, size_t *count, size_t *index) {
    *count = 0;
    if (value.len == 0 || tag == 0) {
        return false;
    }
    size_t high_count = pp_read_u16(value.data);
    uint64_t bits = pp_read_u64(value.data + 2);
    size_t low_count = pp_count_bits(bits);
    *count = low_count + high_count;
    if (tag <= 64) {
        uint64_t bit = (uint64_t)1 << (tag - 1);
        *index = pp_count_bits(bits & (bit - 1));
        return (bits & bit) != 0;
    }
    size_t low = 0;
    size_t high = high_count;
    while (low < high) {
        size_t middle = low + (high - low) / 2;
        uint16_t found = pp_read_u16(value.data + 10 + 2 * middle);
        if (found == tag) {
            *index = low_count + middle;
            return true;
        }
        if (found < tag) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    return false;
}

void pp_ref_message_field(
    const pp_type *type,
    const uint8_t *data,
    size_t len,
    uint16_t tag,
    void *view,
    size_t size
) {
    memset(view, 0, size);
    const pp_message_field *field = pp_message_field_of(PP_INFO(pp_message_info, type), tag);
    if (field == NULL) {
        return;
    }
    pp_bytes slice = {NULL, 0};
    bool present = pp_ref_message_find(data, len, tag, &slice);
    pp_read_option_view(field->type, present, slice, view, size);
}

size_t pp_ref_message_len(const uint8_t *data, size_t len) {
    if (data == NULL || len < 10) {
        return 0;
    }
    return pp_read_u16(data) + pp_count_bits(pp_read_u64(data + 2));
}

pp_unknown_field pp_ref_message_field_at(const uint8_t *data, size_t len, size_t index) {
    pp_unknown_field field = {0, {NULL, 0}};
    size_t count = pp_ref_message_len(data, len);
    if (index < count) {
        pp_bytes value = {data, len};
        field.tag = pp_message_tag_at(value.data, pp_read_u64(value.data + 2), index);
        field.value = pp_message_slice_at(value, count, index);
    }
    return field;
}

bool pp_ref_message_find(const uint8_t *data, size_t len, uint16_t tag, pp_bytes *value) {
    pp_bytes message = {data, len};
    size_t count;
    size_t index;
    if (data == NULL || !pp_message_index(message, tag, &count, &index)) {
        value->data = NULL;
        value->len = 0;
        return false;
    }
    *value = pp_message_slice_at(message, count, index);
    return true;
}

pp_error pp_ref_unknown_fields(
    const pp_type *type,
    const uint8_t *data,
    size_t len,
    pp_arena *arena,
    pp_unknown_fields *fields
) {
    fields->data = NULL;
    fields->len = 0;
    const pp_message_info *info = PP_INFO(pp_message_info, type);
    size_t count = pp_ref_message_len(data, len);
    size_t unknown_count = 0;
    for (size_t i = 0; i < count; i++) {
        if (pp_message_field_of(info, pp_ref_message_field_at(data, len, i).tag) == NULL) {
            unknown_count++;
        }
    }
    if (unknown_count == 0) {
        return PP_OK;
    }
    pp_unknown_field *unknown =
        pp_arena_alloc(arena, sizeof(pp_unknown_field) * unknown_count, _Alignof(pp_unknown_field));
    if (unknown == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    for (size_t i = 0; i < count; i++) {
        pp_unknown_field field = pp_ref_message_field_at(data, len, i);
        if (pp_message_field_of(info, field.tag) == NULL) {
            unknown[fields->len++] = field;
        }
    }
    fields->data = unknown;
    return PP_OK;
}

uint16_t pp_ref_variant_tag(const uint8_t *data, size_t len) {
    return data == NULL || len < 2 ? 0 : pp_read_u16(data);
}

bool pp_ref_variant_case(
    const pp_type *type,
    const uint8_t *data,
    size_t len,
    uint16_t tag,
    void *view,
    size_t size
) {
    if (view != NULL) {
        memset(view, 0, size);
    }
    const pp_variant_case *variant_case = pp_variant_case_of(PP_INFO(pp_variant_info, type), tag);
    if (variant_case == NULL || pp_ref_variant_tag(data, len) != tag) {
        return false;
    }
    if (variant_case->type != NULL && view != NULL) {
        pp_bytes value = {data + 2, len - 2};
        pp_read_view(variant_case->type, value, view);
    }
    return true;
}

bool pp_ref_variant_unknown(const pp_type *type, const uint8_t *data, size_t len, pp_bytes *value) {
    uint16_t tag = pp_ref_variant_tag(data, len);
    if (tag == 0 || pp_variant_case_of(PP_INFO(pp_variant_info, type), tag) != NULL) {
        value->data = NULL;
        value->len = 0;
        return false;
    }
    value->data = data + 2;
    value->len = len - 2;
    return true;
}

/* Collections */

size_t pp_ref_len(const pp_type *type, const uint8_t *data, size_t len) {
    pp_bytes value = {data, len};
    if (type->kind == PP_KIND_ARRAY) {
        return PP_INFO(pp_array_info, type)->len;
    }
    if (data == NULL) {
        return 0;
    }
    switch (type->kind) {
        case PP_KIND_LIST:
        case PP_KIND_SET:
            return pp_list_len(PP_INFO(pp_list_info, type)->element, value);
        case PP_KIND_MAP: {
            pp_bytes values;
            pp_bytes keys = pp_map_keys(value, &values);
            return pp_list_len(PP_INFO(pp_map_info, type)->key, keys);
        }
        default:
            return 0;
    }
}

void pp_ref_element(
    const pp_type *type,
    const uint8_t *data,
    size_t len,
    size_t index,
    void *view,
    size_t size
) {
    memset(view, 0, size);
    size_t count = pp_ref_len(type, data, len);
    if (data == NULL || index >= count) {
        return;
    }
    bool is_list = type->kind != PP_KIND_ARRAY;
    const pp_type *element =
        is_list ? PP_INFO(pp_list_info, type)->element : PP_INFO(pp_array_info, type)->element;
    pp_bytes value = {data, len};
    pp_bytes slice = pp_element_slice(element, value, count, is_list, index);
    pp_read_view(element, slice, view);
}

/** Reads the view of the key, or of the value, of the entry `index` of a valid encoded map. */
static void pp_ref_entry(
    const pp_type *type,
    pp_bytes value,
    size_t index,
    bool is_key,
    void *view,
    size_t size
) {
    memset(view, 0, size);
    if (value.data == NULL) {
        return;
    }
    const pp_map_info *info = PP_INFO(pp_map_info, type);
    pp_bytes values;
    pp_bytes keys = pp_map_keys(value, &values);
    size_t count = pp_list_len(info->key, keys);
    if (index >= count) {
        return;
    }
    pp_bytes slice = is_key ? pp_element_slice(info->key, keys, count, true, index)
                            : pp_element_slice(info->value, values, count, false, index);
    pp_read_view(is_key ? info->key : info->value, slice, view);
}

void pp_ref_key(
    const pp_type *type,
    const uint8_t *data,
    size_t len,
    size_t index,
    void *view,
    size_t size
) {
    pp_bytes value = {data, len};
    pp_ref_entry(type, value, index, true, view, size);
}

void pp_ref_value(
    const pp_type *type,
    const uint8_t *data,
    size_t len,
    size_t index,
    void *view,
    size_t size
) {
    pp_bytes value = {data, len};
    pp_ref_entry(type, value, index, false, view, size);
}

/** Finds the encoded `key` in the `count` valid encoded elements of the `list`. */
static bool pp_search(
    const pp_type *element,
    pp_bytes list,
    size_t count,
    pp_bytes key,
    size_t *index
) {
    size_t low = 0;
    size_t high = count;
    while (low < high) {
        size_t middle = low + (high - low) / 2;
        pp_bytes probe = pp_element_slice(element, list, count, true, middle);
        int order = pp_compare_slices(element, probe, key);
        if (order == 0) {
            *index = middle;
            return true;
        }
        if (order < 0) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    return false;
}

bool pp_ref_find(
    const pp_type *type,
    const uint8_t *data,
    size_t len,
    const void *key,
    size_t *index
) {
    pp_bytes list = {data, len};
    const pp_type *element;
    if (type->kind == PP_KIND_SET) {
        element = PP_INFO(pp_list_info, type)->element;
    } else if (type->kind == PP_KIND_MAP) {
        pp_bytes values;
        list = pp_map_keys(list, &values);
        element = PP_INFO(pp_map_info, type)->key;
    } else {
        return false;
    }
    size_t key_len;
    if (data == NULL) {
        return false;
    }
    if (key == NULL || pp_value_len(element, key, PP_MAX_NESTED_LEVELS, &key_len) != PP_OK) {
        return false;
    }
    uint8_t stack[PP_KEY_STACK_SIZE];
    uint8_t *buffer = key_len <= sizeof stack ? stack : malloc(key_len);
    if (buffer == NULL) {
        return false;
    }
    pp_encode_target target = {buffer, key_len, false};
    (void)pp_encode_value(element, key, PP_MAX_NESTED_LEVELS, target, &key_len);
    pp_bytes encoded = {buffer, key_len};
    size_t found = 0;
    bool is_found = pp_search(element, list, pp_list_len(element, list), encoded, &found);
    if (buffer != stack) {
        free(buffer);
    }
    if (index != NULL) {
        *index = found;
    }
    return is_found;
}
