#include "pp_internal.h"

/**
 * Defines the type `pp_<name>_type` of a scalar of the `kind`, the C `type` and the `fixed_size`.
 */
#define PP_SCALAR(name, kind, type, fixed_size)                                                    \
    const pp_type pp_##name##_type =                                                               \
        {kind, sizeof(type), _Alignof(type), fixed_size, #name, NULL, NULL}

PP_SCALAR(bool, PP_KIND_BOOL, bool, 1);
PP_SCALAR(u8, PP_KIND_U8, uint8_t, 1);
PP_SCALAR(u16, PP_KIND_U16, uint16_t, 2);
PP_SCALAR(u32, PP_KIND_U32, uint32_t, 4);
PP_SCALAR(u64, PP_KIND_U64, uint64_t, 8);
PP_SCALAR(u128, PP_KIND_U128, pp_u128, 16);
PP_SCALAR(i8, PP_KIND_I8, int8_t, 1);
PP_SCALAR(i16, PP_KIND_I16, int16_t, 2);
PP_SCALAR(i32, PP_KIND_I32, int32_t, 4);
PP_SCALAR(i64, PP_KIND_I64, int64_t, 8);
PP_SCALAR(i128, PP_KIND_I128, pp_i128, 16);
PP_SCALAR(f32, PP_KIND_F32, float, 4);
PP_SCALAR(f64, PP_KIND_F64, double, 8);
PP_SCALAR(char, PP_KIND_CHAR, pp_char, 4);
PP_SCALAR(uuid, PP_KIND_UUID, pp_uuid, 16);
PP_SCALAR(string, PP_KIND_STRING, pp_string, PP_VARIABLE_SIZE);
PP_SCALAR(bitset, PP_KIND_BITSET, pp_bitset, PP_VARIABLE_SIZE);
PP_SCALAR(date, PP_KIND_DATE, pp_date, 4);
PP_SCALAR(millitime, PP_KIND_MILLITIME, pp_millitime, 8);
PP_SCALAR(microtime, PP_KIND_MICROTIME, pp_microtime, 8);
PP_SCALAR(nanotime, PP_KIND_NANOTIME, pp_nanotime, 8);
PP_SCALAR(duration, PP_KIND_DURATION, pp_duration, 8);
PP_SCALAR(timeofday, PP_KIND_TIMEOFDAY, pp_timeofday, 8);
PP_SCALAR(f16, PP_KIND_F16, pp_f16, 2);
PP_SCALAR(f128, PP_KIND_F128, pp_f128, 16);
PP_SCALAR(p8, PP_KIND_P8, pp_p8, 1);
PP_SCALAR(p16, PP_KIND_P16, pp_p16, 2);
PP_SCALAR(p32, PP_KIND_P32, pp_p32, 4);
PP_SCALAR(bigint, PP_KIND_BIGINT, pp_bigint, PP_VARIABLE_SIZE);

bool pp_is_utf8(const uint8_t *p, size_t len) {
    size_t i = 0;
    while (i < len) {
        uint8_t b = p[i];
        if (b < 0x80) {
            i++;
            continue;
        }
        size_t extra;
        uint8_t low = 0x80;
        uint8_t high = 0xBF;
        if (b >= 0xC2 && b <= 0xDF) {
            extra = 1;
        } else if (b >= 0xE0 && b <= 0xEF) {
            extra = 2;
            if (b == 0xE0) {
                low = 0xA0;
            } else if (b == 0xED) {
                high = 0x9F;
            }
        } else if (b >= 0xF0 && b <= 0xF4) {
            extra = 3;
            if (b == 0xF0) {
                low = 0x90;
            } else if (b == 0xF4) {
                high = 0x8F;
            }
        } else {
            return false;
        }
        if (len - i <= extra) {
            return false;
        }
        if (p[i + 1] < low || p[i + 1] > high) {
            return false;
        }
        for (size_t k = 2; k <= extra; k++) {
            if (p[i + k] < 0x80 || p[i + k] > 0xBF) {
                return false;
            }
        }
        i += extra + 1;
    }
    return true;
}

const pp_variant_case *pp_variant_case_of(const pp_variant_info *info, uint16_t tag) {
    size_t low = 0;
    size_t high = info->count;
    while (low < high) {
        size_t middle = low + (high - low) / 2;
        uint16_t found = info->cases[middle].tag;
        if (found == tag) {
            return &info->cases[middle];
        }
        if (found < tag) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    return NULL;
}

const pp_message_field *pp_message_field_of(const pp_message_info *info, uint16_t tag) {
    size_t low = 0;
    size_t high = info->count;
    while (low < high) {
        size_t middle = low + (high - low) / 2;
        uint16_t found = info->fields[middle].tag;
        if (found == tag) {
            return &info->fields[middle];
        }
        if (found < tag) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    return NULL;
}

const char *pp_enum_name_of(const pp_enum_info *info, uint16_t tag) {
    size_t low = 0;
    size_t high = info->count;
    while (low < high) {
        size_t middle = low + (high - low) / 2;
        uint16_t found = info->cases[middle].tag;
        if (found == tag) {
            return info->cases[middle].name;
        }
        if (found < tag) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    return NULL;
}
