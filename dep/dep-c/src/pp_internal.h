/**
 * The helpers the files of the runtime share.
 */

#ifndef PP_INTERNAL_H
#define PP_INTERNAL_H

#include "proto_packet.h"

#include <float.h>
#include <limits.h>
#include <string.h>

#if FLT_RADIX != 2 || FLT_MANT_DIG != 24 || DBL_MANT_DIG != 53
#error "the runtime needs IEEE 754 floats & doubles"
#endif

#if CHAR_BIT != 8
#error "the runtime needs 8-bit bytes"
#endif

/** The size of an end of an end list. */
#define PP_END_SIZE 4

/** The nanoseconds of a day. */
#define PP_DAY_NANOS 86400000000000ULL

/** The C layout of every list, set & map. */
typedef struct pp_list_layout {
    void *data;
    size_t len;
} pp_list_layout;

/* Bytes */

static inline uint16_t pp_read_u16(const uint8_t *p) {
    return (uint16_t)(p[0] | (p[1] << 8));
}

static inline uint32_t pp_read_u32(const uint8_t *p) {
    return (uint32_t)p[0] | ((uint32_t)p[1] << 8) | ((uint32_t)p[2] << 16) | ((uint32_t)p[3] << 24);
}

static inline uint64_t pp_read_u64(const uint8_t *p) {
    return (uint64_t)pp_read_u32(p) | ((uint64_t)pp_read_u32(p + 4) << 32);
}

static inline void pp_put_u16(uint8_t *p, uint16_t v) {
    p[0] = (uint8_t)v;
    p[1] = (uint8_t)(v >> 8);
}

static inline void pp_put_u32(uint8_t *p, uint32_t v) {
    p[0] = (uint8_t)v;
    p[1] = (uint8_t)(v >> 8);
    p[2] = (uint8_t)(v >> 16);
    p[3] = (uint8_t)(v >> 24);
}

static inline void pp_put_u64(uint8_t *p, uint64_t v) {
    pp_put_u32(p, (uint32_t)v);
    pp_put_u32(p + 4, (uint32_t)(v >> 32));
}

/** Checks if the `len` bytes are all zeros. */
static inline bool pp_is_zeros(const uint8_t *p, size_t len) {
    for (size_t i = 0; i < len; i++) {
        if (p[i] != 0) {
            return false;
        }
    }
    return true;
}

/* Floats */

static inline uint32_t pp_f32_bits(float value) {
    uint32_t bits;
    memcpy(&bits, &value, sizeof bits);
    return bits;
}

static inline uint64_t pp_f64_bits(double value) {
    uint64_t bits;
    memcpy(&bits, &value, sizeof bits);
    return bits;
}

static inline float pp_f32_from_bits(uint32_t bits) {
    float value;
    memcpy(&value, &bits, sizeof value);
    return value;
}

static inline double pp_f64_from_bits(uint64_t bits) {
    double value;
    memcpy(&value, &bits, sizeof value);
    return value;
}

/** Gets the bits of the one encoding of the `value`: one NaN, & no `-0.0`. */
static inline uint32_t pp_f32_canonical(float value) {
    if (value != value) {
        return 0x7FC00000U;
    }
    return value == 0.0F ? 0 : pp_f32_bits(value);
}

/** Gets the bits of the one encoding of the `value`: one NaN, & no `-0.0`. */
static inline uint64_t pp_f64_canonical(double value) {
    if (value != value) {
        return 0x7FF8000000000000U;
    }
    return value == 0.0 ? 0 : pp_f64_bits(value);
}

/* Values */

/** Checks if the `c` is a Unicode scalar value. */
static inline bool pp_is_char(uint32_t c) {
    return c < 0xD800U || (c >= 0xE000U && c <= 0x10FFFFU);
}

/** Checks if the `len` bytes are well-formed UTF-8. */
bool pp_is_utf8(const uint8_t *p, size_t len);

/** Gets the list of the C value of a list, a set or a map. */
static inline pp_list_layout pp_list_of(const void *value) {
    pp_list_layout list;
    memcpy(&list, value, sizeof list);
    return list;
}

/** Gets the pointer of the C value of a box or a boxed option. */
static inline void *pp_pointer_of(const void *value) {
    void *pointer;
    memcpy((void *)&pointer, value, sizeof pointer);
    return pointer;
}

/** Gets the info of the `type`. */
#define PP_INFO(info_type, type) ((const info_type *)(type)->info)

/**
 * Gets whether the optional `value` of the option `type` is present, & its `base` value.
 *
 * The `type` is an option or a boxed option.
 */
static inline bool pp_option_get(const pp_type *type, const void *value, const void **base) {
    const pp_option_info *info = PP_INFO(pp_option_info, type);
    if (type->kind == PP_KIND_OPTION_BOX) {
        *base = pp_pointer_of(value);
        return *base != NULL;
    }
    bool present;
    memcpy(&present, value, sizeof present);
    *base = (const uint8_t *)value + info->value_offset;
    return present;
}

/**
 * Marks the optional `value` of the option `type` as present, & gets where its base value goes.
 *
 * - The base value of a boxed option is new zeros from the `arena`.
 * - Gets `NULL` when the `arena` is out of memory.
 */
void *pp_option_present(const pp_type *type, void *value, pp_arena *arena);

/** Gets whether the `type` is stored with no presence byte when it is optional. */
static inline bool pp_is_never_zero(const pp_type *type) {
    return type->kind == PP_KIND_ENUM || type->kind == PP_KIND_VARIANT;
}

/** Finds the case of the `tag` in the `cases` of a variant, or `NULL`. */
const pp_variant_case *pp_variant_case_of(const pp_variant_info *info, uint16_t tag);

/** Finds the field of the `tag` in the `fields` of a message, or `NULL`. */
const pp_message_field *pp_message_field_of(const pp_message_info *info, uint16_t tag);

/** Finds the name of the enum case with the `tag`, or `NULL`. */
const char *pp_enum_name_of(const pp_enum_info *info, uint16_t tag);

/* Order */

/**
 * Compares the values `a` & `b` of the `type`, & sets the `order`.
 *
 * The `levels` are the levels left for the values.
 */
pp_error pp_compare_values(
    const pp_type *type,
    const void *a,
    const void *b,
    int levels,
    int *order
);

/**
 * Checks that the `count` elements at the `data`, `stride` bytes apart, are strictly increasing.
 *
 * Fails with the `error` when two aren't.
 */
pp_error pp_check_increasing(
    const pp_type *type,
    const uint8_t *data,
    size_t stride,
    size_t count,
    int levels,
    pp_error error
);

/**
 * Sorts the `count` elements at the `data`, `stride` bytes apart, by the `type` at each.
 *
 * Fails with the `error` when two are the same.
 */
pp_error pp_sort_elements(
    const pp_type *type,
    uint8_t *data,
    size_t stride,
    size_t count,
    int levels,
    pp_error error
);

/* Binary */

/** Where an encoding goes. */
typedef struct pp_encode_target {
    /** The buffer of the bytes that fit, or `NULL` to only count them. */
    uint8_t *buffer;

    /** The bytes of the buffer. */
    size_t capacity;

    /** Whether the values are checked, or were checked by an earlier encoding. */
    bool checks;
} pp_encode_target;

/** Encodes the `value` with the `levels` left to the `target`, & sets the `len` of all of it. */
pp_error pp_encode_value(
    const pp_type *type,
    const void *value,
    int levels,
    pp_encode_target target,
    size_t *len
);

/** Decodes the `len` `bytes` to the `value`, with the `levels` left. */
pp_error pp_decode_value(
    const pp_type *type,
    const uint8_t *bytes,
    size_t len,
    pp_arena *arena,
    int levels,
    void *value
);

/** Gets the `size` bytes from the `arena`, aligned to the `align`, & sets them to zeros. */
void *pp_arena_zeros(pp_arena *arena, size_t size, size_t align);

/* Services */

/** Gets the `reason`, or `PP_REASON_INTERNAL_SERVER_ERROR` when it isn't a reason. */
pp_service_error_reason pp_known_reason(pp_service_error_reason reason);

/**
 * Writes the `head` of the text of an error, & `: ` & the `message` when it isn't `NULL`.
 *
 * - The text goes to the `buffer` of the `capacity` as far as it fits, & is followed by a 0 byte.
 * - Gets the length of all of the text.
 */
size_t pp_service_error_text(const char *head, const char *message, char *buffer, size_t capacity);

#endif
