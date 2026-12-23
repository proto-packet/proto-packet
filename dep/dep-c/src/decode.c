#include "pp_internal.h"

/**
 * A reader of encoded values.
 *
 * - A reader with no arena only validates, and has no values to write: each `out` is `NULL`.
 * - So it checks the bytes the same way, and a ref accepts exactly what decoding does.
 */
typedef struct pp_reader {
    pp_arena *arena;
} pp_reader;

static pp_error pp_decode_any(
    const pp_type *type,
    const uint8_t *p,
    size_t n,
    pp_reader *r,
    int levels,
    void *out
);

/* Memory */

/** Gets the `offset` of the `out`, or `NULL` when there is no `out` to write. */
static void *pp_at(void *out, size_t offset) {
    return out == NULL ? NULL : (uint8_t *)out + offset;
}

/** Copies the `size` bytes of the `value` to the `out`, unless there is no `out` to write. */
static void pp_store(void *out, const void *value, size_t size) {
    if (out != NULL) {
        memcpy(out, value, size);
    }
}

/** Gets zeroed memory for `count` values of the `type`. */
static void *pp_alloc_values(pp_reader *r, const pp_type *type, size_t count) {
    if (count > SIZE_MAX / (type->size == 0 ? 1 : type->size)) {
        return NULL;
    }
    return pp_arena_zeros(r->arena, type->size * count, type->align);
}

/** Copies the `n` bytes to the arena, with a 0 byte after them. */
static const uint8_t *pp_copy_bytes(pp_reader *r, const uint8_t *p, size_t n) {
    if (n == SIZE_MAX) {
        return NULL;
    }
    uint8_t *copy = pp_arena_alloc(r->arena, n + 1, 1);
    if (copy != NULL) {
        if (n > 0) {
            memcpy(copy, p, n);
        }
        copy[n] = 0;
    }
    return copy;
}

void *pp_option_present(const pp_type *type, void *value, pp_arena *arena) {
    const pp_option_info *info = PP_INFO(pp_option_info, type);
    if (type->kind == PP_KIND_OPTION_BOX) {
        void *base = pp_arena_zeros(arena, info->base->size, info->base->align);
        memcpy(value, (const void *)&base, sizeof base);
        return base;
    }
    bool present = true;
    memcpy(value, &present, sizeof present);
    return (uint8_t *)value + info->value_offset;
}

/** Gets the error of `n` bytes for a value of the `size`. */
static pp_error pp_len_error(size_t n, size_t size) {
    return n < size ? PP_ERROR_TOO_SHORT : PP_ERROR_TOO_LONG;
}

/* Scalars */

static pp_error pp_decode_string(const uint8_t *p, size_t n, pp_reader *r, void *out) {
    if (!pp_is_utf8(p, n)) {
        return PP_ERROR_INVALID_UTF8;
    }
    if (r->arena == NULL) {
        return PP_OK;
    }
    const uint8_t *copy = pp_copy_bytes(r, p, n);
    if (copy == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    pp_string string = {(const char *)copy, n};
    memcpy(out, &string, sizeof string);
    return PP_OK;
}

pp_error pp_bitset_len(const uint8_t *p, size_t n, size_t *len) {
    *len = 0;
    if (n == 0) {
        return PP_OK;
    }
    if (n > SIZE_MAX / 8) {
        return PP_ERROR_TOO_LARGE;
    }
    uint8_t last = p[n - 1];
    if (last == 0 || (n == 1 && last == 1)) {
        return PP_ERROR_INVALID_BIT_PADDING;
    }
    size_t marker = 7;
    while ((last >> marker) == 0) {
        marker--;
    }
    *len = (n - 1) * 8 + marker;
    return PP_OK;
}

static pp_error pp_decode_bitset(const uint8_t *p, size_t n, pp_reader *r, void *out) {
    size_t len;
    pp_error error = pp_bitset_len(p, n, &len);
    if (error != PP_OK || len == 0 || r->arena == NULL) {
        return error;
    }
    size_t size = len / 8 + (len % 8 != 0 ? 1 : 0);
    uint8_t *bits = pp_arena_alloc(r->arena, size, 1);
    if (bits == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    memcpy(bits, p, size);
    if (len % 8 != 0) {
        bits[size - 1] = (uint8_t)(bits[size - 1] & ((1U << (len % 8)) - 1));
    }
    pp_bitset bitset = {bits, len};
    memcpy(out, &bitset, sizeof bitset);
    return PP_OK;
}

static pp_error pp_decode_bigint(const uint8_t *p, size_t n, pp_reader *r, void *out) {
    if (!pp_bigint_is_valid((pp_bigint){p, n})) {
        return PP_ERROR_INVALID_BIG_INT;
    }
    if (r->arena == NULL) {
        return PP_OK;
    }
    const uint8_t *copy = n == 0 ? NULL : pp_copy_bytes(r, p, n);
    if (copy == NULL && n > 0) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    pp_bigint bigint = {copy, n};
    memcpy(out, &bigint, sizeof bigint);
    return PP_OK;
}

/** Decodes an `f128` or a `fixed<P, S>`, which is read as it is and then checked. */
static pp_error pp_decode_checked(const pp_type *type, const uint8_t *p, size_t n, void *out) {
    uint8_t value[16];
    pp_read_scalar(type, (pp_bytes){p, n}, value);
    if (type->kind == PP_KIND_F128) {
        pp_f128 f;
        memcpy(&f, value, sizeof f);
        if (!pp_f128_is_valid_bits(f.bits)) {
            return PP_ERROR_INVALID_FLOAT;
        }
    } else if (!pp_fixed_is_valid(type, value)) {
        return PP_ERROR_INVALID_FIXED;
    }
    pp_store(out, value, type->size);
    return PP_OK;
}

static pp_error pp_decode_scalar(
    const pp_type *type,
    const uint8_t *p,
    size_t n,
    pp_reader *r,
    void *out
) {
    switch (type->kind) {
        case PP_KIND_BOOL: {
            if (p[0] > 1) {
                return PP_ERROR_INVALID_BOOL;
            }
            bool b = p[0] == 1;
            pp_store(out, &b, sizeof b);
            return PP_OK;
        }
        case PP_KIND_U8:
        case PP_KIND_I8:
        case PP_KIND_P8:
            pp_store(out, p, 1);
            return PP_OK;
        case PP_KIND_U16:
        case PP_KIND_I16:
        case PP_KIND_ENUM:
        case PP_KIND_P16: {
            uint16_t v = pp_read_u16(p);
            if (type->kind == PP_KIND_ENUM && v == 0) {
                return PP_ERROR_INVALID_ENUM;
            }
            pp_store(out, &v, sizeof v);
            return PP_OK;
        }
        case PP_KIND_F16: {
            uint16_t bits = pp_read_u16(p);
            if (!pp_f16_is_valid_bits(bits)) {
                return PP_ERROR_INVALID_FLOAT;
            }
            pp_store(out, &bits, sizeof bits);
            return PP_OK;
        }
        case PP_KIND_F128:
        case PP_KIND_FIXED64:
        case PP_KIND_FIXED128:
            return pp_decode_checked(type, p, n, out);
        case PP_KIND_BIGINT:
            return pp_decode_bigint(p, n, r, out);
        case PP_KIND_U32:
        case PP_KIND_I32:
        case PP_KIND_CHAR:
        case PP_KIND_DATE:
        case PP_KIND_P32: {
            uint32_t v = pp_read_u32(p);
            if (type->kind == PP_KIND_CHAR && !pp_is_char(v)) {
                return PP_ERROR_INVALID_CHAR;
            }
            pp_store(out, &v, sizeof v);
            return PP_OK;
        }
        case PP_KIND_U64:
        case PP_KIND_I64:
        case PP_KIND_MILLITIME:
        case PP_KIND_MICROTIME:
        case PP_KIND_NANOTIME:
        case PP_KIND_DURATION:
        case PP_KIND_TIMEOFDAY: {
            uint64_t v = pp_read_u64(p);
            if (type->kind == PP_KIND_TIMEOFDAY && v >= PP_DAY_NANOS) {
                return PP_ERROR_INVALID_TIME_OF_DAY;
            }
            pp_store(out, &v, sizeof v);
            return PP_OK;
        }
        case PP_KIND_U128:
        case PP_KIND_I128:
        case PP_KIND_UUID:
            if (out != NULL) {
                pp_read_scalar(type, (pp_bytes){p, n}, out);
            }
            return PP_OK;
        case PP_KIND_F32: {
            uint32_t bits = pp_read_u32(p);
            float v = pp_f32_from_bits(bits);
            if (pp_f32_canonical(v) != bits) {
                return PP_ERROR_INVALID_FLOAT;
            }
            pp_store(out, &v, sizeof v);
            return PP_OK;
        }
        case PP_KIND_F64: {
            uint64_t bits = pp_read_u64(p);
            double v = pp_f64_from_bits(bits);
            if (pp_f64_canonical(v) != bits) {
                return PP_ERROR_INVALID_FLOAT;
            }
            pp_store(out, &v, sizeof v);
            return PP_OK;
        }
        case PP_KIND_STRING:
            return pp_decode_string(p, n, r, out);
        case PP_KIND_BITSET:
            return pp_decode_bitset(p, n, r, out);
        default:
            return PP_ERROR_INVALID_ENUM;
    }
}

/* Ends */

pp_error pp_check_ends(const uint8_t *ends, size_t n, size_t count, size_t first) {
    size_t previous = first;
    for (size_t i = 0; i < count; i++) {
        size_t end = pp_read_u32(ends + PP_END_SIZE * i);
        if (end < previous || end > n) {
            return PP_ERROR_INVALID_END;
        }
        previous = end;
    }
    return PP_OK;
}

/* Structs */

static pp_error pp_decode_struct(
    const pp_type *type,
    const uint8_t *p,
    size_t n,
    pp_reader *r,
    int levels,
    void *out
) {
    if (levels <= 0) {
        return PP_ERROR_NESTED_TOO_DEEP;
    }
    const pp_struct_info *info = PP_INFO(pp_struct_info, type);
    if (n < info->header_size) {
        return PP_ERROR_TOO_SHORT;
    }
    if (info->bit_count % 8 != 0) {
        uint8_t last = p[info->bits_offset + info->bit_count / 8];
        if ((last >> (info->bit_count % 8)) != 0) {
            return PP_ERROR_INVALID_BIT_PADDING;
        }
    }
    const uint8_t *ends = p + info->ends_offset;
    size_t ends_len = n - info->ends_offset;
    size_t first = info->header_size - info->ends_offset;
    if (info->tail_count > 1) {
        pp_error error = pp_check_ends(ends, ends_len, info->tail_count - 1, first);
        if (error != PP_OK) {
            return error;
        }
    }
    for (size_t i = 0; i < info->count; i++) {
        const pp_struct_field *field = &info->fields[i];
        const pp_type *field_type = field->type;
        void *target = pp_at(out, field->offset);
        const uint8_t *slice;
        size_t len;
        if (field->layout == PP_FIELD_TAIL) {
            size_t start;
            size_t end;
            pp_entry_of(ends, ends_len, info->tail_count, first, field->place, &start, &end);
            slice = ends + start;
            len = end - start;
        } else {
            slice = p + field->place;
            len = field->layout == PP_FIELD_BIT ? 0 : field_type->fixed_size;
        }
        if (field->presence != PP_PRESENCE_REQUIRED) {
            const pp_type *base = PP_INFO(pp_option_info, field_type)->base;
            bool present;
            if (field->presence == PP_PRESENCE_BIT) {
                present = pp_bit(p, field->presence_offset, field->presence_bit);
            } else if (field->presence == PP_PRESENCE_ZERO) {
                present = !pp_is_zeros(slice, base->fixed_size);
            } else {
                present = len > 0;
            }
            if (field->layout == PP_FIELD_BYTES) {
                len = base->fixed_size;
            }
            if (!present) {
                bool empty = len == 0;
                if (field->layout == PP_FIELD_BIT) {
                    empty = !pp_bit(p, field->place, field->bit);
                } else if (field->layout != PP_FIELD_TAIL) {
                    empty = pp_is_zeros(slice, len);
                }
                if (!empty) {
                    return PP_ERROR_INVALID_OPTIONAL;
                }
                continue;
            }
            if (target != NULL) {
                target = pp_option_present(field_type, target, r->arena);
                if (target == NULL) {
                    return PP_ERROR_OUT_OF_MEMORY;
                }
            }
            field_type = base;
        }
        pp_error error;
        if (field->layout == PP_FIELD_BIT) {
            bool b = pp_bit(p, field->place, field->bit);
            pp_store(target, &b, sizeof b);
            error = PP_OK;
        } else {
            error = pp_decode_any(field_type, slice, len, r, levels - 1, target);
        }
        if (error != PP_OK) {
            return error;
        }
    }
    return PP_OK;
}

/* Messages */

/** Takes the next tag of a message from its tag `bits`, and then from its `high` tags. */
static uint16_t pp_next_tag(uint64_t *bits, const uint8_t **high) {
    if (*bits != 0) {
#if defined(__GNUC__) || defined(__clang__)
        uint16_t tag = (uint16_t)(__builtin_ctzll(*bits) + 1);
#else
        uint16_t tag = 1;
        for (uint64_t rest = *bits; (rest & 1) == 0; rest >>= 1) {
            tag++;
        }
#endif
        *bits &= *bits - 1;
        return tag;
    }
    uint16_t tag = pp_read_u16(*high);
    *high += 2;
    return tag;
}

static pp_error pp_decode_message(
    const pp_type *type,
    const uint8_t *p,
    size_t n,
    pp_reader *r,
    int levels,
    void *out
) {
    if (levels <= 0) {
        return PP_ERROR_NESTED_TOO_DEEP;
    }
    if (n == 0) {
        return PP_OK;
    }
    if (n < 10) {
        return PP_ERROR_TOO_SHORT;
    }
    const pp_message_info *info = PP_INFO(pp_message_info, type);
    size_t high_count = pp_read_u16(p);
    if (high_count > UINT16_MAX - 64U) {
        return PP_ERROR_INVALID_MESSAGE;
    }
    uint64_t bits = pp_read_u64(p + 2);
    size_t count = pp_count_bits(bits) + high_count;
    if (count == 0) {
        return PP_ERROR_INVALID_MESSAGE;
    }
    size_t ends_offset = 10 + 2 * high_count;
    size_t header_size = ends_offset + PP_END_SIZE * (count - 1);
    if (n < header_size) {
        return PP_ERROR_TOO_SHORT;
    }
    const uint8_t *high = p + 10;
    for (size_t i = 0; i < high_count; i++) {
        uint16_t tag = pp_read_u16(high + 2 * i);
        if (tag <= 64 || (i > 0 && tag <= pp_read_u16(high + 2 * (i - 1)))) {
            return PP_ERROR_INVALID_MESSAGE;
        }
    }
    const uint8_t *ends = p + ends_offset;
    size_t ends_len = n - ends_offset;
    size_t first = header_size - ends_offset;
    pp_error error = pp_check_ends(ends, ends_len, count - 1, first);
    if (error != PP_OK) {
        return error;
    }
    size_t unknown_count = 0;
    uint64_t walk_bits = bits;
    const uint8_t *walk_high = high;
    for (size_t i = 0; i < count; i++) {
        uint16_t tag = pp_next_tag(&walk_bits, &walk_high);
        if (pp_message_field_of(info, tag) == NULL) {
            unknown_count++;
        }
    }
    pp_unknown_fields unknown = {NULL, 0};
    if (unknown_count > 0 && r->arena != NULL) {
        unknown.data = pp_arena_zeros(
            r->arena,
            sizeof(pp_unknown_field) * unknown_count,
            _Alignof(pp_unknown_field)
        );
        if (unknown.data == NULL) {
            return PP_ERROR_OUT_OF_MEMORY;
        }
    }
    walk_bits = bits;
    walk_high = high;
    for (size_t i = 0; i < count; i++) {
        uint16_t tag = pp_next_tag(&walk_bits, &walk_high);
        size_t start;
        size_t end;
        pp_entry_of(ends, ends_len, count, first, i, &start, &end);
        const pp_message_field *field = pp_message_field_of(info, tag);
        if (field == NULL) {
            if (unknown.len == unknown_count) {
                return PP_ERROR_INVALID_MESSAGE;
            }
            if (unknown.data != NULL) {
                pp_unknown_field *unknown_field = &unknown.data[unknown.len];
                unknown_field->tag = tag;
                unknown_field->value.len = end - start;
                unknown_field->value.data = pp_copy_bytes(r, ends + start, end - start);
                if (unknown_field->value.data == NULL) {
                    return PP_ERROR_OUT_OF_MEMORY;
                }
            }
            unknown.len++;
            continue;
        }
        void *target = pp_at(out, field->offset);
        if (target != NULL) {
            target = pp_option_present(field->type, target, r->arena);
            if (target == NULL) {
                return PP_ERROR_OUT_OF_MEMORY;
            }
        }
        const pp_type *base = PP_INFO(pp_option_info, field->type)->base;
        error = pp_decode_any(base, ends + start, end - start, r, levels - 1, target);
        if (error != PP_OK) {
            return error;
        }
    }
    pp_store(pp_at(out, info->unknown_offset), &unknown, sizeof unknown);
    return PP_OK;
}

/* Variants */

static pp_error pp_decode_variant(
    const pp_type *type,
    const uint8_t *p,
    size_t n,
    pp_reader *r,
    int levels,
    void *out
) {
    if (levels <= 0) {
        return PP_ERROR_NESTED_TOO_DEEP;
    }
    if (n < 2) {
        return PP_ERROR_TOO_SHORT;
    }
    uint16_t tag = pp_read_u16(p);
    if (tag == 0) {
        return PP_ERROR_INVALID_VARIANT;
    }
    pp_store(out, &tag, sizeof tag);
    const pp_variant_info *info = PP_INFO(pp_variant_info, type);
    void *target = pp_at(out, info->value_offset);
    const pp_variant_case *variant_case = pp_variant_case_of(info, tag);
    if (variant_case == NULL) {
        if (target == NULL) {
            return PP_OK;
        }
        pp_bytes bytes = {pp_copy_bytes(r, p + 2, n - 2), n - 2};
        if (bytes.data == NULL) {
            return PP_ERROR_OUT_OF_MEMORY;
        }
        memcpy(target, &bytes, sizeof bytes);
        return PP_OK;
    }
    if (variant_case->type == NULL) {
        return n == 2 ? PP_OK : PP_ERROR_TOO_LONG;
    }
    return pp_decode_any(variant_case->type, p + 2, n - 2, r, levels - 1, target);
}

/* Arrays, Lists and Maps */

pp_error pp_list_count(const pp_type *element, const uint8_t *p, size_t n, size_t *count) {
    *count = 0;
    if (n == 0) {
        return PP_OK;
    }
    if (element->kind == PP_KIND_BOOL) {
        return pp_bitset_len(p, n, count);
    }
    size_t fixed_size = element->fixed_size;
    if (fixed_size != PP_VARIABLE_SIZE && fixed_size > 0) {
        if (n % fixed_size != 0) {
            return PP_ERROR_INVALID_LIST;
        }
        *count = n / fixed_size;
        return PP_OK;
    }
    if (n < 4) {
        return PP_ERROR_TOO_SHORT;
    }
    size_t value = pp_read_u32(p);
    if (value == 0) {
        return PP_ERROR_INVALID_LIST;
    }
    if (value - 1 > (n - 4) / PP_END_SIZE) {
        return PP_ERROR_TOO_SHORT;
    }
    *count = value;
    return PP_OK;
}

/**
 * Decodes the `count` elements of an array or a list to the `data`, `stride` bytes apart.
 *
 * The `count` of a list is the one of `pp_list_count`.
 */
static pp_error pp_decode_elements(
    const pp_type *element,
    const uint8_t *p,
    size_t n,
    uint8_t *data,
    size_t stride,
    size_t count,
    bool is_list,
    pp_reader *r,
    int levels
) {
    if (count == 0) {
        return n == 0 ? PP_OK : PP_ERROR_TOO_LONG;
    }
    if (element->kind == PP_KIND_BOOL) {
        size_t len = count / 8 + (count % 8 != 0 ? 1 : 0);
        if (!is_list) {
            if (n != len) {
                return pp_len_error(n, len);
            }
            if (count % 8 != 0 && (p[len - 1] >> (count % 8)) != 0) {
                return PP_ERROR_INVALID_BIT_PADDING;
            }
        }
        for (size_t i = 0; i < count; i++) {
            bool b = ((p[i / 8] >> (i % 8)) & 1) != 0;
            pp_store(pp_at(data, i * stride), &b, sizeof b);
        }
        return PP_OK;
    }
    size_t fixed_size = element->fixed_size;
    if (fixed_size != PP_VARIABLE_SIZE && (fixed_size > 0 || !is_list)) {
        if (fixed_size == 0) {
            return n == 0 ? PP_OK : PP_ERROR_TOO_LONG;
        }
        if (n / count != fixed_size || n % count != 0) {
            return count > SIZE_MAX / fixed_size ? PP_ERROR_TOO_SHORT
                                                 : pp_len_error(n, fixed_size * count);
        }
        for (size_t i = 0; i < count; i++) {
            pp_error error = pp_decode_any(
                element,
                p + i * fixed_size,
                fixed_size,
                r,
                levels,
                pp_at(data, i * stride)
            );
            if (error != PP_OK) {
                return error;
            }
        }
        return PP_OK;
    }
    if (is_list) {
        p += 4;
        n -= 4;
    }
    if (count - 1 > n / PP_END_SIZE) {
        return PP_ERROR_TOO_SHORT;
    }
    size_t first = PP_END_SIZE * (count - 1);
    pp_error error = pp_check_ends(p, n, count - 1, first);
    if (error != PP_OK) {
        return error;
    }
    for (size_t i = 0; i < count; i++) {
        size_t start;
        size_t end;
        pp_entry_of(p, n, count, first, i, &start, &end);
        error = pp_decode_any(element, p + start, end - start, r, levels, pp_at(data, i * stride));
        if (error != PP_OK) {
            return error;
        }
    }
    return PP_OK;
}

static pp_error pp_decode_list(
    const pp_type *type,
    const uint8_t *p,
    size_t n,
    pp_reader *r,
    int levels,
    void *out
) {
    const pp_type *element = PP_INFO(pp_list_info, type)->element;
    pp_list_layout list = {NULL, 0};
    pp_error error = pp_list_count(element, p, n, &list.len);
    if (error != PP_OK || list.len == 0) {
        return error;
    }
    if (r->arena != NULL) {
        list.data = pp_alloc_values(r, element, list.len);
        if (list.data == NULL) {
            return PP_ERROR_OUT_OF_MEMORY;
        }
        memcpy(out, &list, sizeof list);
    }
    error = pp_decode_elements(element, p, n, list.data, element->size, list.len, true, r, levels);
    if (error == PP_OK && type->kind == PP_KIND_SET && r->arena == NULL) {
        pp_bytes elements = {p, n};
        error = pp_check_encoded_increasing(element, elements, list.len, PP_ERROR_INVALID_SET);
    } else if (error == PP_OK && type->kind == PP_KIND_SET) {
        error = pp_check_increasing(
            element,
            list.data,
            element->size,
            list.len,
            levels,
            PP_ERROR_INVALID_SET
        );
    }
    return error;
}

static pp_error pp_decode_map(
    const pp_type *type,
    const uint8_t *p,
    size_t n,
    pp_reader *r,
    int levels,
    void *out
) {
    if (n == 0) {
        return PP_OK;
    }
    if (n < 4) {
        return PP_ERROR_TOO_SHORT;
    }
    const pp_map_info *info = PP_INFO(pp_map_info, type);
    size_t keys_end = pp_read_u32(p);
    if (keys_end <= 4 || keys_end > n) {
        return PP_ERROR_INVALID_MAP;
    }
    pp_list_layout map = {NULL, 0};
    pp_error error = pp_list_count(info->key, p + 4, keys_end - 4, &map.len);
    if (error != PP_OK) {
        return error;
    }
    uint8_t *entries = NULL;
    if (r->arena != NULL) {
        if (map.len > SIZE_MAX / info->entry_size) {
            return PP_ERROR_OUT_OF_MEMORY;
        }
        entries = pp_arena_zeros(r->arena, info->entry_size * map.len, info->entry_align);
        if (entries == NULL) {
            return PP_ERROR_OUT_OF_MEMORY;
        }
        map.data = entries;
        memcpy(out, &map, sizeof map);
    }
    error = pp_decode_elements(
        info->key,
        p + 4,
        keys_end - 4,
        entries,
        info->entry_size,
        map.len,
        true,
        r,
        levels
    );
    if (error != PP_OK) {
        return error;
    }
    error = pp_decode_elements(
        info->value,
        p + keys_end,
        n - keys_end,
        pp_at(entries, info->value_offset),
        info->entry_size,
        map.len,
        false,
        r,
        levels
    );
    if (error != PP_OK) {
        return error;
    }
    if (r->arena == NULL) {
        pp_bytes keys = {p + 4, keys_end - 4};
        return pp_check_encoded_increasing(info->key, keys, map.len, PP_ERROR_INVALID_MAP);
    }
    return pp_check_increasing(
        info->key,
        entries,
        info->entry_size,
        map.len,
        levels,
        PP_ERROR_INVALID_MAP
    );
}

/* Options and Boxes */

static pp_error pp_decode_option(
    const pp_type *type,
    const uint8_t *p,
    size_t n,
    pp_reader *r,
    int levels,
    void *out
) {
    const pp_type *base = PP_INFO(pp_option_info, type)->base;
    if (pp_is_never_zero(base)) {
        if (n == 0 || (base->kind == PP_KIND_ENUM && pp_is_zeros(p, n))) {
            return PP_OK;
        }
    } else {
        if (n == 0) {
            return PP_ERROR_TOO_SHORT;
        }
        uint8_t presence = p[0];
        p++;
        n--;
        if (presence > 1) {
            return PP_ERROR_INVALID_OPTIONAL;
        }
        if (presence == 0) {
            return pp_is_zeros(p, n) && (base->fixed_size != PP_VARIABLE_SIZE || n == 0)
                ? PP_OK
                : PP_ERROR_INVALID_OPTIONAL;
        }
    }
    void *target = NULL;
    if (out != NULL) {
        target = pp_option_present(type, out, r->arena);
        if (target == NULL) {
            return PP_ERROR_OUT_OF_MEMORY;
        }
    }
    return pp_decode_any(base, p, n, r, levels, target);
}

static pp_error pp_decode_box(
    const pp_type *type,
    const uint8_t *p,
    size_t n,
    pp_reader *r,
    int levels,
    void *out
) {
    const pp_type *base = PP_INFO(pp_option_info, type)->base;
    void *target = NULL;
    if (out != NULL) {
        target = pp_alloc_values(r, base, 1);
        if (target == NULL) {
            return PP_ERROR_OUT_OF_MEMORY;
        }
        memcpy(out, (const void *)&target, sizeof target);
    }
    return pp_decode_any(base, p, n, r, levels, target);
}

/* Any */

/** Decodes a struct, a message or a variant by walking the info of its `type`. */
static pp_error pp_decode_walk(
    const pp_type *type,
    const uint8_t *p,
    size_t n,
    pp_reader *r,
    int levels,
    void *out
) {
    switch (type->kind) {
        case PP_KIND_STRUCT:
            return pp_decode_struct(type, p, n, r, levels, out);
        case PP_KIND_MESSAGE:
            return pp_decode_message(type, p, n, r, levels, out);
        default:
            return pp_decode_variant(type, p, n, r, levels, out);
    }
}

static pp_error pp_decode_any(
    const pp_type *type,
    const uint8_t *p,
    size_t n,
    pp_reader *r,
    int levels,
    void *out
) {
    if (type->fixed_size != PP_VARIABLE_SIZE && n != type->fixed_size) {
        return pp_len_error(n, type->fixed_size);
    }
    switch (type->kind) {
        case PP_KIND_STRUCT:
        case PP_KIND_MESSAGE:
        case PP_KIND_VARIANT:
            if (type->codec != NULL) {
                return type->codec->read(p, n, r->arena, levels, out);
            }
            return pp_decode_walk(type, p, n, r, levels, out);
        case PP_KIND_ARRAY: {
            const pp_array_info *info = PP_INFO(pp_array_info, type);
            const pp_type *element = info->element;
            return pp_decode_elements(
                element,
                p,
                n,
                out,
                element->size,
                info->len,
                false,
                r,
                levels
            );
        }
        case PP_KIND_LIST:
        case PP_KIND_SET:
            return pp_decode_list(type, p, n, r, levels, out);
        case PP_KIND_MAP:
            return pp_decode_map(type, p, n, r, levels, out);
        case PP_KIND_OPTION:
        case PP_KIND_OPTION_BOX:
            return pp_decode_option(type, p, n, r, levels, out);
        case PP_KIND_BOX:
            return pp_decode_box(type, p, n, r, levels, out);
        default:
            return pp_decode_scalar(type, p, n, r, out);
    }
}

pp_error pp_decode_value(
    const pp_type *type,
    const uint8_t *bytes,
    size_t len,
    pp_arena *arena,
    int levels,
    void *value
) {
    pp_reader r = {arena};
    return pp_decode_any(type, bytes, len, &r, levels, value);
}

/* Generated Code */

pp_error pp_load_string(const uint8_t *p, size_t n, pp_arena *arena, pp_string *value) {
    pp_reader r = {arena};
    return pp_decode_string(p, n, &r, value);
}

pp_error pp_load_bitset(const uint8_t *p, size_t n, pp_arena *arena, pp_bitset *value) {
    pp_reader r = {arena};
    return pp_decode_bitset(p, n, &r, value);
}

pp_error pp_load_bigint(const uint8_t *p, size_t n, pp_arena *arena, pp_bigint *value) {
    pp_reader r = {arena};
    return pp_decode_bigint(p, n, &r, value);
}

pp_error pp_load_unknown(const uint8_t *p, size_t n, pp_arena *arena, pp_bytes *value) {
    if (arena == NULL) {
        return PP_OK;
    }
    pp_reader r = {arena};
    value->data = pp_copy_bytes(&r, p, n);
    value->len = n;
    return value->data == NULL ? PP_ERROR_OUT_OF_MEMORY : PP_OK;
}

pp_error pp_load_box(pp_arena *arena, size_t size, size_t align, void *box) {
    void *base = NULL;
    if (arena != NULL) {
        base = pp_arena_zeros(arena, size, align);
        if (base == NULL) {
            return PP_ERROR_OUT_OF_MEMORY;
        }
    }
    memcpy(box, (const void *)&base, sizeof base);
    return PP_OK;
}

pp_error pp_load_value(
    const pp_type *type,
    const uint8_t *p,
    size_t n,
    pp_arena *arena,
    int levels,
    void *value
) {
    pp_reader r = {arena};
    return pp_decode_any(type, p, n, &r, levels, arena == NULL ? NULL : value);
}

pp_error pp_walk_read(
    const pp_type *type,
    const uint8_t *p,
    size_t n,
    pp_arena *arena,
    int levels,
    void *value
) {
    pp_reader r = {arena};
    return pp_decode_walk(type, p, n, &r, levels, arena == NULL ? NULL : value);
}

/* Public */

/** The bytes read in place of `NULL` bytes, which have no length. */
static const uint8_t pp_no_bytes[16] = {0};

pp_error pp_validate(const pp_type *type, const uint8_t *bytes, size_t len) {
    if (type == NULL || (bytes == NULL && len > 0)) {
        return PP_ERROR_NULL;
    }
    pp_reader r = {NULL};
    return pp_decode_any(
        type,
        bytes == NULL ? pp_no_bytes : bytes,
        len,
        &r,
        PP_MAX_NESTED_LEVELS,
        NULL
    );
}

pp_error pp_decode(
    const pp_type *type,
    const uint8_t *bytes,
    size_t len,
    pp_arena *arena,
    void *value
) {
    if (type == NULL || value == NULL || arena == NULL || (bytes == NULL && len > 0)) {
        return PP_ERROR_NULL;
    }
    memset(value, 0, type->size);
    pp_error error = pp_decode_value(
        type,
        bytes == NULL ? pp_no_bytes : bytes,
        len,
        arena,
        PP_MAX_NESTED_LEVELS,
        value
    );
    if (error != PP_OK) {
        memset(value, 0, type->size);
    }
    return error;
}
