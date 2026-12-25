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

/** The C layout of every list, set and map. */
typedef struct pp_list_layout {
    void *data;
    size_t len;
} pp_list_layout;

/** The C layout of every buf. */
typedef struct pp_buf_layout {
    uint8_t *data;
    size_t len;
    size_t capacity;
} pp_buf_layout;

/** The C layout of every mut. */
typedef struct pp_mut_layout {
    uint8_t *data;
    size_t len;
} pp_mut_layout;

/** The levels left for the values in a struct, a message or a variant of a ref, a buf or a mut. */
#define PP_FIELD_LEVELS (PP_MAX_NESTED_LEVELS - 1)

/* Bytes */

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

/* Numbers */

/** Gets the key whose order is the order of the `f16` `value`, with the NaN last. */
uint16_t pp_f16_order_key(pp_f16 value);

/** Gets the key whose order is the order of the `f128` `value`, with the NaN last. */
pp_u128 pp_f128_order_key(pp_f128 value);

/** Gets the order of the valid `bigint` values `a` and `b`, as numbers. */
int pp_bigint_compare(pp_bigint a, pp_bigint b);

/**
 * The most digits of a `bigint` in JSON.
 *
 * A longer one takes so long to convert that it blocks a server.
 */
#define PP_BIGINT_JSON_DIGITS 4300

/** The most bytes of a `bigint` of `PP_BIGINT_JSON_DIGITS` digits. */
#define PP_BIGINT_JSON_SIZE 1786

/**
 * Writes the decimal text of the valid `value` to new memory from `malloc`, and gets its `len`.
 *
 * Gets `NULL` when it is out of memory.
 */
char *pp_bigint_text_malloc(pp_bigint value, size_t *len);

/* Values */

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
 * Gets whether the optional `value` of the option `type` is present, and its `base` value.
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
 * Marks the optional `value` of the option `type` as present, and gets where its base value goes.
 *
 * - The base value of a boxed option is new zeros from the `arena`.
 * - Gets `NULL` when the `arena` is out of memory.
 */
void *pp_option_present(const pp_type *type, void *value, pp_arena *arena);

/** Gets whether the `type` is stored with no presence byte when it is optional. */
static inline bool pp_is_never_zero(const pp_type *type) {
    return type->kind == PP_KIND_ENUM || type->kind == PP_KIND_VARIANT;
}

/** Gets the type of a value of the `type` that is set, which is the value in it for a box. */
static inline const pp_type *pp_unboxed(const pp_type *type) {
    return type->kind == PP_KIND_BOX ? PP_INFO(pp_option_info, type)->base : type;
}

/** Gets the type of the value of the struct `field`, inside its option when it is optional. */
static inline const pp_type *pp_field_base(const pp_struct_field *field) {
    if (field->presence == PP_PRESENCE_REQUIRED) {
        return pp_unboxed(field->type);
    }
    return PP_INFO(pp_option_info, field->type)->base;
}

/** Finds the case of the `tag` in the `cases` of a variant, or `NULL`. */
const pp_variant_case *pp_variant_case_of(const pp_variant_info *info, uint16_t tag);

/** Finds the field of the `tag` in the `fields` of a message, or `NULL`. */
const pp_message_field *pp_message_field_of(const pp_message_info *info, uint16_t tag);

/** Finds the name of the enum case with the `tag`, or `NULL`. */
const char *pp_enum_name_of(const pp_enum_info *info, uint16_t tag);

/** Gets the bit of the byte at the `offset` of the `p`. */
static inline bool pp_bit(const uint8_t *p, size_t offset, uint8_t bit) {
    return ((p[offset] >> bit) & 1) != 0;
}

/** Sets the bit of the byte at the `offset` of the `p` to the `value`. */
static inline void pp_set_bit(uint8_t *p, size_t offset, uint8_t bit, bool value) {
    uint8_t mask = (uint8_t)(1U << bit);
    p[offset] = (uint8_t)(value ? p[offset] | mask : p[offset] & ~mask);
}

/** Gets the start and the end of the value `index` of `count`, after a checked end list at `p`. */
static inline void pp_entry_of(
    const uint8_t *p,
    size_t n,
    size_t count,
    size_t first,
    size_t index,
    size_t *start,
    size_t *end
) {
    *start = index == 0 ? first : pp_read_u32(p + PP_END_SIZE * (index - 1));
    *end = index + 1 == count ? n : pp_read_u32(p + PP_END_SIZE * index);
}

/** Gets the number of bits of the bitset of the `n` bytes. */
pp_error pp_bitset_len(const uint8_t *p, size_t n, size_t *len);

/** Gets the number of elements of the list of the `n` bytes. */
pp_error pp_list_count(const pp_type *element, const uint8_t *p, size_t n, size_t *count);

/* Refs */

/** The bytes of a `bool` stored as a bit, read as if it were stored as a byte. */
extern const uint8_t pp_bit_bytes[2];

/**
 * Gets the bytes of the `field` of the valid encoded struct `value`, and whether it is present.
 *
 * - The bytes of a `bool` stored as a bit are one of the `pp_bit_bytes`.
 * - The bytes are of the value of an optional field, without its presence.
 */
bool pp_struct_slice(
    const pp_struct_info *info,
    pp_bytes value,
    const pp_struct_field *field,
    pp_bytes *slice
);

/** Gets the bytes of the element `index` of the `count` elements of a valid array or list. */
pp_bytes pp_element_slice(
    const pp_type *element,
    pp_bytes value,
    size_t count,
    bool is_list,
    size_t index
);

/** Gets whether the valid encoded option of the `type` is present, and the bytes of its value. */
bool pp_option_slice(const pp_type *type, pp_bytes value, pp_bytes *base);

/** Gets the keys of the valid encoded map `value` as a list, and the bytes of its values. */
pp_bytes pp_map_keys(pp_bytes value, pp_bytes *values);

/** Reads the C value of the valid encoded scalar `value` of the `type` to the `out`. */
void pp_read_scalar(const pp_type *type, pp_bytes value, void *out);

/** Compares the valid encoded values `a` and `b` of the `type`, in the order of `pp_compare`. */
int pp_compare_slices(const pp_type *type, pp_bytes a, pp_bytes b);

/**
 * Finds the encoded `key` in the `count` increasing elements of the valid encoded `list`.
 *
 * Sets the `index` to where it is, or to where it would go.
 */
bool pp_search_slices(
    const pp_type *element,
    pp_bytes list,
    size_t count,
    pp_bytes key,
    size_t *index
);

/**
 * Checks that the `count` elements of the valid encoded `list` are strictly increasing.
 *
 * Fails with the `error` when two aren't.
 */
pp_error pp_check_encoded_increasing(
    const pp_type *element,
    pp_bytes list,
    size_t count,
    pp_error error
);

/* Order */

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

/** Encodes the `value` with the `levels` left to the `target`, and sets the `len` of all of it. */
pp_error pp_encode_value(
    const pp_type *type,
    const void *value,
    int levels,
    pp_encode_target target,
    size_t *len
);

/** Encodes the `value` of the `type` with the `levels` left, checking it, and gets its `len`. */
static inline pp_error pp_value_len(
    const pp_type *type,
    const void *value,
    int levels,
    size_t *len
) {
    pp_encode_target target = {NULL, 0, true};
    return pp_encode_value(type, value, levels, target, len);
}

/**
 * Decodes the `len` `bytes` to the `value`, with the `levels` left.
 *
 * With no `arena` and no `value`, it only validates the bytes.
 */
pp_error pp_decode_value(
    const pp_type *type,
    const uint8_t *bytes,
    size_t len,
    pp_arena *arena,
    int levels,
    void *value
);

/** Gets the `size` bytes from the `arena`, aligned to the `align`, and sets them to zeros. */
void *pp_arena_zeros(pp_arena *arena, size_t size, size_t align);

/* Bufs */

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
pp_error pp_encode_field_value(const pp_type *type, const void *value, pp_encoded_value *encoded);

/** Frees the `encoded` value. */
void pp_encoded_value_free(pp_encoded_value *encoded);

/**
 * Sets the `field` of the `type` in the `buf` to its encoded `value`, which isn't from the buf.
 *
 * - The `field` is the index of a tail field of a struct, or the tag of a field of a message.
 * - The buf is left as it was when this fails.
 */
pp_error pp_buf_set_encoded(const pp_type *type, void *buf, size_t field, pp_bytes value);

/* Services */

/** Gets the `c` in lowercase, when it is an ASCII letter. */
char pp_ascii_lower(char c);

/** Gets the `reason`, or `PP_REASON_INTERNAL_SERVER_ERROR` when it isn't a reason. */
pp_service_error_reason pp_known_reason(pp_service_error_reason reason);

/**
 * Writes the `head` of the text of an error, and `: ` and the `message` when it isn't `NULL`.
 *
 * - The text goes to the `buffer` of the `capacity` as far as it fits, and is followed by a 0 byte.
 * - Gets the length of all of the text.
 */
size_t pp_service_error_text(const char *head, const char *message, char *buffer, size_t capacity);

/** Decodes the `len` `bytes` in the `format` to the `value` of the `type`. */
pp_error pp_format_decode(
    const pp_type *type,
    pp_format format,
    const uint8_t *bytes,
    size_t len,
    pp_arena *arena,
    void *value
);

/** Encodes the `value` of the `type` in the `format` to the `bytes` in the `arena`. */
pp_error pp_format_encode(
    const pp_type *type,
    pp_format format,
    const void *value,
    pp_arena *arena,
    pp_bytes *bytes
);

#endif
