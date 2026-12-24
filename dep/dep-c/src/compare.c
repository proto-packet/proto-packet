#include "pp_internal.h"

#include <stdlib.h>

/** Gets -1, 0 or 1 for the order of `a` and `b`. */
#define PP_ORDER(a, b) ((a) < (b) ? -1 : (a) > (b) ? 1 : 0)

/**
 * Compares the values `a` and `b` of the `type`, and sets the `order`.
 *
 * The `levels` are the levels left for the values.
 */
static pp_error pp_compare_values(
    const pp_type *type,
    const void *a,
    const void *b,
    int levels,
    int *order
);

/** Gets the order of the `a` and the `b` floats, with every NaN the same and after every number. */
static int pp_compare_floats(double a, double b) {
    bool a_nan = a != a;
    bool b_nan = b != b;
    if (a_nan || b_nan) {
        return PP_ORDER(a_nan, b_nan);
    }
    return PP_ORDER(a, b);
}

/** Gets the order of the `a_len` and the `b_len` bytes, where a prefix is first. */
static int pp_compare_bytes(const void *a, size_t a_len, const void *b, size_t b_len) {
    size_t len = a_len < b_len ? a_len : b_len;
    int order = len == 0 ? 0 : memcmp(a, b, len);
    if (order != 0) {
        return order < 0 ? -1 : 1;
    }
    return PP_ORDER(a_len, b_len);
}

static int pp_compare_bitsets(pp_bitset a, pp_bitset b) {
    size_t len = a.len < b.len ? a.len : b.len;
    for (size_t i = 0; i < len; i++) {
        int a_bit = (a.bits[i / 8] >> (i % 8)) & 1;
        int b_bit = (b.bits[i / 8] >> (i % 8)) & 1;
        if (a_bit != b_bit) {
            return PP_ORDER(a_bit, b_bit);
        }
    }
    return PP_ORDER(a.len, b.len);
}

/** Gets the order of two scalars of the `type`. */
static int pp_compare_scalars(const pp_type *type, const void *a, const void *b) {
    switch (type->kind) {
        case PP_KIND_BOOL: {
            bool x;
            bool y;
            memcpy(&x, a, sizeof x);
            memcpy(&y, b, sizeof y);
            return PP_ORDER(x, y);
        }
        case PP_KIND_U8:
        case PP_KIND_P8: {
            uint8_t x;
            uint8_t y;
            memcpy(&x, a, sizeof x);
            memcpy(&y, b, sizeof y);
            return PP_ORDER(x, y);
        }
        case PP_KIND_U16:
        case PP_KIND_ENUM:
        case PP_KIND_P16: {
            uint16_t x;
            uint16_t y;
            memcpy(&x, a, sizeof x);
            memcpy(&y, b, sizeof y);
            return PP_ORDER(x, y);
        }
        case PP_KIND_F16: {
            pp_f16 x;
            pp_f16 y;
            memcpy(&x, a, sizeof x);
            memcpy(&y, b, sizeof y);
            return PP_ORDER(pp_f16_order_key(x), pp_f16_order_key(y));
        }
        case PP_KIND_F128: {
            pp_f128 x;
            pp_f128 y;
            memcpy(&x, a, sizeof x);
            memcpy(&y, b, sizeof y);
            pp_u128 x_key = pp_f128_order_key(x);
            pp_u128 y_key = pp_f128_order_key(y);
            if (x_key.high != y_key.high) {
                return PP_ORDER(x_key.high, y_key.high);
            }
            return PP_ORDER(x_key.low, y_key.low);
        }
        case PP_KIND_BIGINT: {
            pp_bigint x;
            pp_bigint y;
            memcpy(&x, a, sizeof x);
            memcpy(&y, b, sizeof y);
            return pp_bigint_compare(x, y);
        }
        case PP_KIND_U32:
        case PP_KIND_CHAR:
        case PP_KIND_P32: {
            uint32_t x;
            uint32_t y;
            memcpy(&x, a, sizeof x);
            memcpy(&y, b, sizeof y);
            return PP_ORDER(x, y);
        }
        case PP_KIND_U64:
        case PP_KIND_TIMEOFDAY: {
            uint64_t x;
            uint64_t y;
            memcpy(&x, a, sizeof x);
            memcpy(&y, b, sizeof y);
            return PP_ORDER(x, y);
        }
        case PP_KIND_I8: {
            int8_t x;
            int8_t y;
            memcpy(&x, a, sizeof x);
            memcpy(&y, b, sizeof y);
            return PP_ORDER(x, y);
        }
        case PP_KIND_I16: {
            int16_t x;
            int16_t y;
            memcpy(&x, a, sizeof x);
            memcpy(&y, b, sizeof y);
            return PP_ORDER(x, y);
        }
        case PP_KIND_I32:
        case PP_KIND_DATE: {
            int32_t x;
            int32_t y;
            memcpy(&x, a, sizeof x);
            memcpy(&y, b, sizeof y);
            return PP_ORDER(x, y);
        }
        case PP_KIND_I64:
        case PP_KIND_MILLITIME:
        case PP_KIND_MICROTIME:
        case PP_KIND_NANOTIME:
        case PP_KIND_DURATION:
        case PP_KIND_FIXED64: {
            int64_t x;
            int64_t y;
            memcpy(&x, a, sizeof x);
            memcpy(&y, b, sizeof y);
            return PP_ORDER(x, y);
        }
        case PP_KIND_U128: {
            pp_u128 x;
            pp_u128 y;
            memcpy(&x, a, sizeof x);
            memcpy(&y, b, sizeof y);
            return x.high != y.high ? PP_ORDER(x.high, y.high) : PP_ORDER(x.low, y.low);
        }
        case PP_KIND_I128:
        case PP_KIND_FIXED128: {
            pp_i128 x;
            pp_i128 y;
            memcpy(&x, a, sizeof x);
            memcpy(&y, b, sizeof y);
            return x.high != y.high ? PP_ORDER(x.high, y.high) : PP_ORDER(x.low, y.low);
        }
        case PP_KIND_F32: {
            float x;
            float y;
            memcpy(&x, a, sizeof x);
            memcpy(&y, b, sizeof y);
            return pp_compare_floats((double)x, (double)y);
        }
        case PP_KIND_F64: {
            double x;
            double y;
            memcpy(&x, a, sizeof x);
            memcpy(&y, b, sizeof y);
            return pp_compare_floats(x, y);
        }
        case PP_KIND_UUID:
            return pp_compare_bytes(a, 16, b, 16);
        case PP_KIND_STRING: {
            pp_string x;
            pp_string y;
            memcpy(&x, a, sizeof x);
            memcpy(&y, b, sizeof y);
            return pp_compare_bytes(x.data, x.len, y.data, y.len);
        }
        case PP_KIND_BITSET: {
            pp_bitset x;
            pp_bitset y;
            memcpy(&x, a, sizeof x);
            memcpy(&y, b, sizeof y);
            return pp_compare_bitsets(x, y);
        }
        default:
            return 0;
    }
}

/** Encodes the `value` of the `type` to new memory from `malloc`. */
static pp_error pp_encode_malloc(
    const pp_type *type,
    const void *value,
    int levels,
    uint8_t **bytes,
    size_t *len
) {
    *bytes = NULL;
    pp_encode_target count = {NULL, 0, true};
    pp_error error = pp_encode_value(type, value, levels, count, len);
    if (error != PP_OK || *len == 0) {
        return error;
    }
    *bytes = malloc(*len);
    if (*bytes == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    pp_encode_target target = {*bytes, *len, false};
    return pp_encode_value(type, value, levels, target, len);
}

/** Compares a message or a variant by its encoding. */
static pp_error pp_compare_encoded(
    const pp_type *type,
    const void *a,
    const void *b,
    int levels,
    int *order
) {
    uint8_t *a_bytes;
    uint8_t *b_bytes = NULL;
    size_t a_len;
    size_t b_len;
    pp_error error = pp_encode_malloc(type, a, levels, &a_bytes, &a_len);
    if (error == PP_OK) {
        error = pp_encode_malloc(type, b, levels, &b_bytes, &b_len);
    }
    if (error == PP_OK) {
        *order = pp_compare_bytes(a_bytes, a_len, b_bytes, b_len);
    }
    free(a_bytes);
    free(b_bytes);
    return error;
}

/** Compares the `count` elements at the `a` and at the `b`, `stride` bytes apart. */
static pp_error pp_compare_elements(
    const pp_type *element,
    const uint8_t *a,
    const uint8_t *b,
    size_t stride,
    size_t count,
    int levels,
    int *order
) {
    for (size_t i = 0; i < count; i++) {
        pp_error error = pp_compare_values(element, a + i * stride, b + i * stride, levels, order);
        if (error != PP_OK || *order != 0) {
            return error;
        }
    }
    *order = 0;
    return PP_OK;
}

static pp_error pp_compare_lists(
    const pp_type *type,
    const void *a,
    const void *b,
    int levels,
    int *order
) {
    pp_list_layout x = pp_list_of(a);
    pp_list_layout y = pp_list_of(b);
    size_t len = x.len < y.len ? x.len : y.len;
    if (len > 0 && (x.data == NULL || y.data == NULL)) {
        return PP_ERROR_NULL;
    }
    pp_error error = PP_OK;
    *order = 0;
    if (type->kind == PP_KIND_MAP) {
        const pp_map_info *info = PP_INFO(pp_map_info, type);
        for (size_t i = 0; i < len && error == PP_OK && *order == 0; i++) {
            const uint8_t *a_entry = (const uint8_t *)x.data + i * info->entry_size;
            const uint8_t *b_entry = (const uint8_t *)y.data + i * info->entry_size;
            error = pp_compare_values(info->key, a_entry, b_entry, levels, order);
            if (error == PP_OK && *order == 0) {
                a_entry += info->value_offset;
                b_entry += info->value_offset;
                error = pp_compare_values(info->value, a_entry, b_entry, levels, order);
            }
        }
    } else if (len > 0) {
        const pp_type *element = PP_INFO(pp_list_info, type)->element;
        error = pp_compare_elements(element, x.data, y.data, element->size, len, levels, order);
    }
    if (error == PP_OK && *order == 0) {
        *order = PP_ORDER(x.len, y.len);
    }
    return error;
}

static pp_error pp_compare_options(
    const pp_type *type,
    const void *a,
    const void *b,
    int levels,
    int *order
) {
    const void *x;
    const void *y;
    bool x_present = pp_option_get(type, a, &x);
    bool y_present = pp_option_get(type, b, &y);
    if (!x_present || !y_present) {
        *order = PP_ORDER(x_present, y_present);
        return PP_OK;
    }
    return pp_compare_values(PP_INFO(pp_option_info, type)->base, x, y, levels, order);
}

static pp_error pp_compare_values(
    const pp_type *type,
    const void *a,
    const void *b,
    int levels,
    int *order
) {
    *order = 0;
    switch (type->kind) {
        case PP_KIND_STRUCT: {
            if (levels <= 0) {
                return PP_ERROR_NESTED_TOO_DEEP;
            }
            const pp_struct_info *info = PP_INFO(pp_struct_info, type);
            for (size_t i = 0; i < info->count; i++) {
                const pp_struct_field *field = &info->fields[i];
                const uint8_t *x = (const uint8_t *)a + field->offset;
                const uint8_t *y = (const uint8_t *)b + field->offset;
                pp_error error = pp_compare_values(field->type, x, y, levels - 1, order);
                if (error != PP_OK || *order != 0) {
                    return error;
                }
            }
            return PP_OK;
        }
        case PP_KIND_MESSAGE:
        case PP_KIND_VARIANT:
            return pp_compare_encoded(type, a, b, levels, order);
        case PP_KIND_ARRAY: {
            const pp_array_info *info = PP_INFO(pp_array_info, type);
            const pp_type *element = info->element;
            return pp_compare_elements(element, a, b, element->size, info->len, levels, order);
        }
        case PP_KIND_LIST:
        case PP_KIND_SET:
        case PP_KIND_MAP:
            return pp_compare_lists(type, a, b, levels, order);
        case PP_KIND_OPTION:
        case PP_KIND_OPTION_BOX:
            return pp_compare_options(type, a, b, levels, order);
        case PP_KIND_BOX: {
            const void *x = pp_pointer_of(a);
            const void *y = pp_pointer_of(b);
            if (x == NULL || y == NULL) {
                return PP_ERROR_NULL;
            }
            return pp_compare_values(PP_INFO(pp_option_info, type)->base, x, y, levels, order);
        }
        default:
            *order = pp_compare_scalars(type, a, b);
            return PP_OK;
    }
}

pp_error pp_check_increasing(
    const pp_type *type,
    const uint8_t *data,
    size_t stride,
    size_t count,
    int levels,
    pp_error error
) {
    for (size_t i = 1; i < count; i++) {
        int order;
        pp_error compare_error =
            pp_compare_values(type, data + (i - 1) * stride, data + i * stride, levels, &order);
        if (compare_error != PP_OK) {
            return compare_error;
        }
        if (order >= 0) {
            return error;
        }
    }
    return PP_OK;
}

/* Encoded Values */

/** A C value of any scalar, which a scalar is read to so it can be compared. */
typedef union pp_scalar {
    pp_u128 u128;
    pp_string string;
    pp_bitset bitset;
    pp_bigint bigint;
    double f64;
    uint64_t u64;
} pp_scalar;

/** Compares the `count` valid encoded elements of the arrays or the lists `a` and `b`. */
static int pp_compare_slice_elements(
    const pp_type *element,
    pp_bytes a,
    pp_bytes b,
    size_t count,
    bool is_list
) {
    for (size_t i = 0; i < count; i++) {
        pp_bytes x = pp_element_slice(element, a, count, is_list, i);
        pp_bytes y = pp_element_slice(element, b, count, is_list, i);
        int order = pp_compare_slices(element, x, y);
        if (order != 0) {
            return order;
        }
    }
    return 0;
}

/** Compares the valid encoded lists or sets `a` and `b` of the `element` type. */
static int pp_compare_slice_lists(const pp_type *element, pp_bytes a, pp_bytes b) {
    size_t a_count = 0;
    size_t b_count = 0;
    (void)pp_list_count(element, a.data, a.len, &a_count);
    (void)pp_list_count(element, b.data, b.len, &b_count);
    size_t count = a_count < b_count ? a_count : b_count;
    for (size_t i = 0; i < count; i++) {
        pp_bytes x = pp_element_slice(element, a, a_count, true, i);
        pp_bytes y = pp_element_slice(element, b, b_count, true, i);
        int order = pp_compare_slices(element, x, y);
        if (order != 0) {
            return order;
        }
    }
    return PP_ORDER(a_count, b_count);
}

/** Compares the valid encoded maps `a` and `b` of the `type`. */
static int pp_compare_slice_maps(const pp_type *type, pp_bytes a, pp_bytes b) {
    const pp_map_info *info = PP_INFO(pp_map_info, type);
    pp_bytes a_values;
    pp_bytes b_values;
    pp_bytes a_keys = pp_map_keys(a, &a_values);
    pp_bytes b_keys = pp_map_keys(b, &b_values);
    size_t a_count = 0;
    size_t b_count = 0;
    (void)pp_list_count(info->key, a_keys.data, a_keys.len, &a_count);
    (void)pp_list_count(info->key, b_keys.data, b_keys.len, &b_count);
    size_t count = a_count < b_count ? a_count : b_count;
    for (size_t i = 0; i < count; i++) {
        pp_bytes x = pp_element_slice(info->key, a_keys, a_count, true, i);
        pp_bytes y = pp_element_slice(info->key, b_keys, b_count, true, i);
        int order = pp_compare_slices(info->key, x, y);
        if (order == 0) {
            x = pp_element_slice(info->value, a_values, a_count, false, i);
            y = pp_element_slice(info->value, b_values, b_count, false, i);
            order = pp_compare_slices(info->value, x, y);
        }
        if (order != 0) {
            return order;
        }
    }
    return PP_ORDER(a_count, b_count);
}

/** Compares the valid encoded structs `a` and `b` of the `type`, field by field. */
static int pp_compare_slice_structs(const pp_type *type, pp_bytes a, pp_bytes b) {
    const pp_struct_info *info = PP_INFO(pp_struct_info, type);
    for (size_t i = 0; i < info->count; i++) {
        const pp_struct_field *field = &info->fields[i];
        pp_bytes x;
        pp_bytes y;
        bool x_present = pp_struct_slice(info, a, field, &x);
        bool y_present = pp_struct_slice(info, b, field, &y);
        int order = PP_ORDER(x_present, y_present);
        if (order == 0 && x_present) {
            const pp_type *field_type = field->type;
            if (field->presence != PP_PRESENCE_REQUIRED) {
                field_type = PP_INFO(pp_option_info, field_type)->base;
            }
            order = pp_compare_slices(field_type, x, y);
        }
        if (order != 0) {
            return order;
        }
    }
    return 0;
}

int pp_compare_slices(const pp_type *type, pp_bytes a, pp_bytes b) {
    switch (type->kind) {
        case PP_KIND_STRUCT:
            return pp_compare_slice_structs(type, a, b);
        case PP_KIND_MESSAGE:
        case PP_KIND_VARIANT:
            return pp_compare_bytes(a.data, a.len, b.data, b.len);
        case PP_KIND_ARRAY: {
            const pp_array_info *info = PP_INFO(pp_array_info, type);
            return pp_compare_slice_elements(info->element, a, b, info->len, false);
        }
        case PP_KIND_LIST:
        case PP_KIND_SET:
            return pp_compare_slice_lists(PP_INFO(pp_list_info, type)->element, a, b);
        case PP_KIND_MAP:
            return pp_compare_slice_maps(type, a, b);
        case PP_KIND_OPTION:
        case PP_KIND_OPTION_BOX: {
            pp_bytes x;
            pp_bytes y;
            bool x_present = pp_option_slice(type, a, &x);
            bool y_present = pp_option_slice(type, b, &y);
            if (!x_present || !y_present) {
                return PP_ORDER(x_present, y_present);
            }
            return pp_compare_slices(PP_INFO(pp_option_info, type)->base, x, y);
        }
        case PP_KIND_BOX:
            return pp_compare_slices(PP_INFO(pp_option_info, type)->base, a, b);
        default: {
            pp_scalar x;
            pp_scalar y;
            memset(&x, 0, sizeof x);
            memset(&y, 0, sizeof y);
            pp_read_scalar(type, a, &x);
            pp_read_scalar(type, b, &y);
            return pp_compare_scalars(type, &x, &y);
        }
    }
}

pp_error pp_check_encoded_increasing(
    const pp_type *element,
    pp_bytes list,
    size_t count,
    pp_error error
) {
    for (size_t i = 1; i < count; i++) {
        pp_bytes a = pp_element_slice(element, list, count, true, i - 1);
        pp_bytes b = pp_element_slice(element, list, count, true, i);
        if (pp_compare_slices(element, a, b) >= 0) {
            return error;
        }
    }
    return PP_OK;
}

/* Sorting */

/** The state of a sort. */
typedef struct pp_sorter {
    const pp_type *type;
    size_t stride;
    int levels;
    pp_error error;
    pp_error repeated;
    uint8_t *scratch;
} pp_sorter;

/** Sorts the `count` elements at the `data` with a merge sort. */
static void pp_merge_sort(pp_sorter *s, uint8_t *data, size_t count) {
    if (count < 2 || s->error != PP_OK) {
        return;
    }
    size_t half = count / 2;
    pp_merge_sort(s, data, half);
    pp_merge_sort(s, data + half * s->stride, count - half);
    if (s->error != PP_OK) {
        return;
    }
    uint8_t *left = data;
    uint8_t *left_end = data + half * s->stride;
    uint8_t *right = left_end;
    uint8_t *right_end = data + count * s->stride;
    uint8_t *out = s->scratch;
    while (left < left_end && right < right_end) {
        int order;
        s->error = pp_compare_values(s->type, left, right, s->levels, &order);
        if (s->error == PP_OK && order == 0) {
            s->error = s->repeated;
        }
        if (s->error != PP_OK) {
            return;
        }
        uint8_t **next = order < 0 ? &left : &right;
        memcpy(out, *next, s->stride);
        *next += s->stride;
        out += s->stride;
    }
    memcpy(out, left, (size_t)(left_end - left));
    out += left_end - left;
    memcpy(out, right, (size_t)(right_end - right));
    memcpy(data, s->scratch, count * s->stride);
}

pp_error pp_sort_elements(
    const pp_type *type,
    uint8_t *data,
    size_t stride,
    size_t count,
    int levels,
    pp_error error
) {
    if (count < 2) {
        return PP_OK;
    }
    if (count > SIZE_MAX / stride) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    pp_sorter s = {type, stride, levels, PP_OK, error, malloc(count * stride)};
    if (s.scratch == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    pp_merge_sort(&s, data, count);
    free(s.scratch);
    return s.error;
}

/* Public */

pp_error pp_compare(const pp_type *type, const void *a, const void *b, int *order) {
    if (order == NULL) {
        return PP_ERROR_NULL;
    }
    *order = 0;
    if (type == NULL || a == NULL || b == NULL) {
        return PP_ERROR_NULL;
    }
    return pp_compare_values(type, a, b, PP_MAX_NESTED_LEVELS, order);
}

pp_error pp_sort(const pp_type *type, void *value) {
    if (type == NULL || value == NULL) {
        return PP_ERROR_NULL;
    }
    pp_list_layout list = pp_list_of(value);
    if (list.len > 0 && list.data == NULL) {
        return PP_ERROR_NULL;
    }
    if (type->kind == PP_KIND_SET) {
        const pp_type *element = PP_INFO(pp_list_info, type)->element;
        return pp_sort_elements(
            element,
            list.data,
            element->size,
            list.len,
            PP_MAX_NESTED_LEVELS,
            PP_ERROR_INVALID_SET
        );
    }
    if (type->kind == PP_KIND_MAP) {
        const pp_map_info *info = PP_INFO(pp_map_info, type);
        return pp_sort_elements(
            info->key,
            list.data,
            info->entry_size,
            list.len,
            PP_MAX_NESTED_LEVELS,
            PP_ERROR_INVALID_MAP
        );
    }
    return PP_OK;
}
