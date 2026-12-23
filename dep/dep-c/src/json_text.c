#include "pp_json.h"

#include <float.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>

/* Floats */

/**
 * The bits of the powers of 5 in the tables of the float writer, which is Ryu by Ulf Adams.
 *
 * - A power 5^i is `5^i * 2^(125 - b)`, rounded down, where `b` is the bits of 5^i.
 * - Its inverse is `2^(124 + b) / 5^i + 1`, rounded down.
 * - The tables hold every 26th power, and the rest are made from them.
 */
#define PP_POW5_BITS 125

/** The step between the powers of 5 in the tables. */
#define PP_POW5_STEP 26

/** The powers 5^0 to 5^25. */
static const uint64_t pp_pow5_small[PP_POW5_STEP] = {
    0x1U,
    0x5U,
    0x19U,
    0x7DU,
    0x271U,
    0xC35U,
    0x3D09U,
    0x1312DU,
    0x5F5E1U,
    0x1DCD65U,
    0x9502F9U,
    0x2E90EDDU,
    0xE8D4A51U,
    0x48C27395U,
    0x16BCC41E9U,
    0x71AFD498DU,
    0x2386F26FC1U,
    0xB1A2BC2EC5U,
    0x3782DACE9D9U,
    0x1158E460913DU,
    0x56BC75E2D631U,
    0x1B1AE4D6E2EF5U,
    0x878678326EAC9U,
    0x2A5A058FC295EDU,
    0xD3C21BCECCEDA1U,
    0x422CA8B0A00A425U,
};

/** The powers 5^(26 * n), in 64-bit halves, low first. */
static const uint64_t pp_pow5_bases[13][2] = {
    {0x0000000000000000U, 0x1000000000000000U},
    {0x0000000000000000U, 0x14ADF4B7320334B9U},
    {0x0E549208B31ADB10U, 0x1ABA4714957D300DU},
    {0x6DC6AD264D8F0866U, 0x1145B7E285BF98F5U},
    {0xEB1DBD923D8596CAU, 0x1652EFDC6018A1FCU},
    {0xB4C1B80B22AE923CU, 0x1CDA62055B2D9D83U},
    {0x5BB28B4E8F7E4C30U, 0x12A5568B9F52F416U},
    {0xF08AED437682D4FBU, 0x1819651531F9E78FU},
    {0xB4EE134AD99BF150U, 0x1F25C186A6F04C28U},
    {0x16499ECB70C25F03U, 0x1420EB449C8842E6U},
    {0x85A56EAD360865B0U, 0x1A03FDE214CAF085U},
    {0x093DB1D57999890BU, 0x10CFEB353A97DAD8U},
    {0xCF38BB735E3F36ACU, 0x15BAAF44FA52673EU},
};

/** The inverses of the powers 5^(26 * n) minus 1, in 64-bit halves, low first. */
static const uint64_t pp_inverse_bases[13][2] = {
    {0x0000000000000000U, 0x2000000000000000U},
    {0x52A6C95FC0655033U, 0x18C240C4AECB13BBU},
    {0x7CA8D50071DFC805U, 0x1327FC58DA0F6FF5U},
    {0x6520247D3556476DU, 0x1DA48CE468E7C702U},
    {0x6139CDD76802E6E8U, 0x16EF5B40C2FC7779U},
    {0xF951A7FF43DE8C78U, 0x11BEBDF578B2F391U},
    {0x7BE8BEE8D6E957E7U, 0x1B758D848FAC54B0U},
    {0x8BD3F9E999A423E9U, 0x153EDA614071A3B7U},
    {0x0848F973CB3EE3CDU, 0x10701BD527B4978CU},
    {0x153285EBB9EFBFA1U, 0x196FBB9BB44DB44DU},
    {0xADEEE7F86C07B695U, 0x13AE3591F5B4D936U},
    {0x4D686A4EAF182221U, 0x1E74404F3DAADA91U},
    {0x98C0A106E09EBD9EU, 0x17900EA4FDA7C257U},
};

/** What is added to the powers of 5 made from the bases, 2 bits per power, low first. */
static const uint32_t pp_pow5_corrections[21] = {
    0x00000000U, 0x00000000U, 0x00000000U, 0x00000000U, 0x40000000U, 0x59695995U, 0x55545555U,
    0x56555515U, 0x41150504U, 0x40555410U, 0x44555145U, 0x44504540U, 0x45555550U, 0x40004000U,
    0x96440440U, 0x55565565U, 0x54454045U, 0x40154151U, 0x55559155U, 0x51405555U, 0x00000105U,
};

/** What is added to the inverses made from the bases, 2 bits per inverse, low first. */
static const uint32_t pp_inverse_corrections[19] = {
    0xA9A99AA9U, 0x595AAA9AU, 0x65596555U, 0x55955969U, 0x95565555U, 0x966AAAAAU, 0x555559A9U,
    0x55565599U, 0x95555555U, 0x99555596U, 0xA59A99A5U, 0xAAAA55A9U, 0xA6BAAAA9U, 0x95559555U,
    0x56555556U, 0x55565A55U, 0xA6A6A966U, 0x5AAAAAA9U, 0x00000015U,
};

/** Gets the bits of 5^`e`, which is 1 for 5^0. */
static int pp_pow5_bits(uint32_t e) {
    return (int)((e * 1217359U) >> 19) + 1;
}

/** Gets `e` times log10(2), rounded down. */
static uint32_t pp_log10_pow2(uint32_t e) {
    return (e * 78913U) >> 18;
}

/** Gets `e` times log10(5), rounded down. */
static uint32_t pp_log10_pow5(uint32_t e) {
    return (e * 732923U) >> 20;
}

#ifdef __SIZEOF_INT128__
/** The 128-bit integer of GCC and Clang. */
__extension__ typedef unsigned __int128 pp_native_u128;
#endif

/** Multiplies the `a` and the `b`, and gets the low half of the product, with the `high` one. */
static uint64_t pp_multiply(uint64_t a, uint64_t b, uint64_t *high) {
#ifdef __SIZEOF_INT128__
    pp_native_u128 product = (pp_native_u128)a * b;
    *high = (uint64_t)(product >> 64);
    return (uint64_t)product;
#else
    uint64_t low = (a & 0xFFFFFFFFU) * (b & 0xFFFFFFFFU);
    uint64_t middle = (a >> 32) * (b & 0xFFFFFFFFU) + (low >> 32);
    uint64_t middle2 = (a & 0xFFFFFFFFU) * (b >> 32) + (middle & 0xFFFFFFFFU);
    *high = (a >> 32) * (b >> 32) + (middle >> 32) + (middle2 >> 32);
    return (middle2 << 32) | (low & 0xFFFFFFFFU);
#endif
}

/** Gets the 64 bits of the `low` and the `high` halves from the bit `shift`, which is 1 to 63. */
static uint64_t pp_shift_right(uint64_t low, uint64_t high, int shift) {
    return (high << (64 - shift)) | (low >> shift);
}

/** Multiplies the 128 bits of the `halves` by the `m`, and gets the 192 bits, low first. */
static void pp_multiply_wide(const uint64_t halves[2], uint64_t m, uint64_t product[3]) {
    uint64_t high0;
    product[0] = pp_multiply(m, halves[0], &high0);
    uint64_t high1;
    uint64_t low1 = pp_multiply(m, halves[1], &high1);
    product[1] = high0 + low1;
    product[2] = high1 + (product[1] < high0 ? 1 : 0);
}

/**
 * Gets a power from its `base` in the tables and the small power 5^`offset` between them.
 *
 * - Their product is shifted right by the `shift`, and the `correction` fixes its rounding.
 */
static void pp_power_from(
    const uint64_t base[2],
    uint32_t offset,
    int shift,
    uint32_t correction,
    uint64_t power[2]
) {
    if (offset == 0) {
        power[0] = base[0] + correction;
        power[1] = base[1];
        return;
    }
    uint64_t product[3];
    pp_multiply_wide(base, pp_pow5_small[offset], product);
    power[0] = pp_shift_right(product[0], product[1], shift) + correction;
    power[1] = pp_shift_right(product[1], product[2], shift);
}

/** Gets the power 5^`i` of the tables. */
static void pp_pow5(uint32_t i, uint64_t power[2]) {
    uint32_t base = i / PP_POW5_STEP;
    int shift = pp_pow5_bits(i) - pp_pow5_bits(base * PP_POW5_STEP);
    uint32_t correction = (pp_pow5_corrections[i / 16] >> (i % 16 * 2)) & 3;
    pp_power_from(pp_pow5_bases[base], i % PP_POW5_STEP, shift, correction, power);
}

/** Gets the inverse of the power 5^`i` of the tables. */
static void pp_inverse_pow5(uint32_t i, uint64_t power[2]) {
    uint32_t base = (i + PP_POW5_STEP - 1) / PP_POW5_STEP;
    int shift = pp_pow5_bits(base * PP_POW5_STEP) - pp_pow5_bits(i);
    uint32_t correction = (pp_inverse_corrections[i / 16] >> (i % 16 * 2)) & 3;
    pp_power_from(pp_inverse_bases[base], base * PP_POW5_STEP - i, shift, correction, power);
}

/** Multiplies the `m` by the `power`, and shifts the product right by the `shift`, 65 to 127. */
static uint64_t pp_multiply_shift(uint64_t m, const uint64_t power[2], int shift) {
    uint64_t product[3];
    pp_multiply_wide(power, m, product);
    return pp_shift_right(product[1], product[2], shift - 64);
}

/** Checks if the `value` is a multiple of 5^`e`. */
static bool pp_is_multiple_of_pow5(uint64_t value, uint32_t e) {
    uint32_t count = 0;
    while (count < e && value % 5 == 0) {
        value /= 5;
        count++;
    }
    return count == e;
}

/**
 * The interval of the decimals that read back as a float, times a power of 10 and rounded down.
 *
 * - The `middle` is the float, and the `low` and the `high` are halfway to its neighbors.
 * - The ends read back as the float when it `is_even`, as reads round ties to even.
 * - An end `is_*_exact` when it had no fraction, and only zeros were removed from it.
 * - The `last` is the last digit removed from the `middle`.
 */
typedef struct pp_interval {
    uint64_t low;
    uint64_t middle;
    uint64_t high;
    int exponent;
    bool is_even;
    bool is_low_exact;
    bool is_middle_exact;
    unsigned last;
} pp_interval;

/** Scales the interval of the `m` with its `m_low` end, times 2 to the `e2`, which is at least 0. */
static void pp_interval_up(uint64_t m, uint64_t m_low, int e2, pp_interval *v) {
    uint32_t q = pp_log10_pow2((uint32_t)e2) - (e2 > 3 ? 1U : 0U);
    int shift = (int)q - e2 + PP_POW5_BITS + pp_pow5_bits(q) - 1;
    uint64_t power[2];
    pp_inverse_pow5(q, power);
    v->exponent = (int)q;
    v->low = pp_multiply_shift(m_low, power, shift);
    v->middle = pp_multiply_shift(m, power, shift);
    v->high = pp_multiply_shift(m + 2, power, shift);
    if (q > 21) {
        return;
    }
    if (m % 5 == 0) {
        v->is_middle_exact = pp_is_multiple_of_pow5(m, q);
    } else if (v->is_even) {
        v->is_low_exact = pp_is_multiple_of_pow5(m_low, q);
    } else {
        v->high -= pp_is_multiple_of_pow5(m + 2, q) ? 1 : 0;
    }
}

/** Scales the interval of the `m` with its `m_low` end, times 2 to the `e2`, which is below 0. */
static void pp_interval_down(uint64_t m, uint64_t m_low, int e2, pp_interval *v) {
    uint32_t q = pp_log10_pow5((uint32_t)-e2) - (e2 < -1 ? 1U : 0U);
    uint32_t i = (uint32_t)-e2 - q;
    int shift = (int)q - pp_pow5_bits(i) + PP_POW5_BITS;
    uint64_t power[2];
    pp_pow5(i, power);
    v->exponent = (int)q + e2;
    v->low = pp_multiply_shift(m_low, power, shift);
    v->middle = pp_multiply_shift(m, power, shift);
    v->high = pp_multiply_shift(m + 2, power, shift);
    if (q <= 1) {
        v->is_middle_exact = true;
        v->is_low_exact = v->is_even && m - m_low == 2;
        v->high -= v->is_even ? 0 : 1;
    } else if (q < 63) {
        v->is_middle_exact = (m & (((uint64_t)1 << q) - 1)) == 0;
    }
}

/** Removes the last digit of the ends and the middle of the interval `v`. */
static void pp_interval_remove(pp_interval *v) {
    v->is_low_exact = v->is_low_exact && v->low % 10 == 0;
    v->is_middle_exact = v->is_middle_exact && v->last == 0;
    v->last = (unsigned)(v->middle % 10);
    v->low /= 10;
    v->middle /= 10;
    v->high /= 10;
    v->exponent++;
}

/** Gets the closest of the shortest decimals in the interval `v`, when an end is exact. */
static uint64_t pp_closest_exact(pp_interval *v) {
    while (v->high / 10 > v->low / 10) {
        pp_interval_remove(v);
    }
    while (v->is_low_exact && v->low % 10 == 0) {
        pp_interval_remove(v);
    }
    if (v->is_middle_exact && v->last == 5 && v->middle % 2 == 0) {
        v->last = 4;
    }
    bool is_low_out = v->middle == v->low && (!v->is_even || !v->is_low_exact);
    return v->middle + (is_low_out || v->last >= 5 ? 1 : 0);
}

/** Gets the closest of the shortest decimals in the interval `v`, when neither end is exact. */
static uint64_t pp_closest(pp_interval *v) {
    bool is_up = false;
    while (v->high / 100 > v->low / 100) {
        is_up = v->middle % 100 >= 50;
        v->low /= 100;
        v->middle /= 100;
        v->high /= 100;
        v->exponent += 2;
    }
    if (v->high / 10 > v->low / 10) {
        is_up = v->middle % 10 >= 5;
        v->low /= 10;
        v->middle /= 10;
        v->high /= 10;
        v->exponent++;
    }
    return v->middle + (v->middle == v->low || is_up ? 1 : 0);
}

/** A decimal: the `digits` times 10 to the `exponent`. */
typedef struct pp_decimal {
    uint64_t digits;
    int exponent;
} pp_decimal;

/**
 * Gets the shortest decimal that reads back as the float `m2` times 2 to the `e2`.
 *
 * - Of the shortest ones, it is the closest, with ties to even.
 * - The gap to the float below is half the gap above when `is_low_closer`, at a power of 2.
 */
static void pp_shortest(uint64_t m2, int e2, bool is_low_closer, pp_decimal *decimal) {
    pp_interval v = {.is_even = (m2 & 1) == 0};
    uint64_t m = 4 * m2;
    uint64_t m_low = m - (is_low_closer ? 1 : 2);
    if (e2 >= 2) {
        pp_interval_up(m, m_low, e2 - 2, &v);
    } else {
        pp_interval_down(m, m_low, e2 - 2, &v);
    }
    bool is_exact = v.is_low_exact || v.is_middle_exact;
    decimal->digits = is_exact ? pp_closest_exact(&v) : pp_closest(&v);
    decimal->exponent = v.exponent;
}

/** Gets the shortest decimal of the positive finite `value`, which is a `float` when `is_f32`. */
static void pp_float_decimal(double value, bool is_f32, pp_decimal *decimal) {
    uint64_t bits;
    if (is_f32) {
        float f = (float)value;
        uint32_t f_bits;
        memcpy(&f_bits, &f, sizeof f_bits);
        bits = f_bits;
    } else {
        memcpy(&bits, &value, sizeof bits);
    }
    int fraction_bits = is_f32 ? 23 : 52;
    int bias = is_f32 ? 127 : 1023;
    uint64_t fraction = bits & (((uint64_t)1 << fraction_bits) - 1);
    int exponent = (int)(bits >> fraction_bits);
    uint64_t m2 = exponent == 0 ? fraction : fraction | ((uint64_t)1 << fraction_bits);
    int e2 = (exponent == 0 ? 1 : exponent) - bias - fraction_bits;
    pp_shortest(m2, e2, fraction == 0 && exponent > 1, decimal);
}

/** Appends the `len` bytes of the `text` at the `out`, and gets the end. */
static char *pp_append(char *out, const char *text, size_t len) {
    memcpy(out, text, len);
    return out + len;
}

/** Appends the `count` zeros at the `out`, and gets the end. */
static char *pp_append_zeros(char *out, int count) {
    for (int i = 0; i < count; i++) {
        *out++ = '0';
    }
    return out;
}

/** Appends the `e+N` or `e-N` text of the `exponent` at the `out`, and gets the end. */
static char *pp_append_exponent(char *out, int exponent) {
    *out++ = 'e';
    *out++ = exponent < 0 ? '-' : '+';
    uint64_t magnitude = exponent < 0 ? (uint64_t)-(int64_t)exponent : (uint64_t)exponent;
    return out + pp_u64_text(magnitude, out);
}

size_t pp_float_text(double value, bool is_f32, char *text) {
    char *out = text;
    if (value == 0) {
        memcpy(text, "0.0", 4);
        return 3;
    }
    if (value < 0) {
        *out++ = '-';
        value = -value;
    }
    pp_decimal decimal;
    pp_float_decimal(value, is_f32, &decimal);
    char digits[24];
    int len = (int)pp_u64_text(decimal.digits, digits);
    int kk = decimal.exponent + len;
    int most = is_f32 ? 13 : 16;
    int least = is_f32 ? -6 : -5;
    if (len <= kk && kk <= most) {
        out = pp_append(out, digits, (size_t)len);
        out = pp_append_zeros(out, kk - len);
        out = pp_append(out, ".0", 2);
    } else if (0 < kk && kk <= most) {
        out = pp_append(out, digits, (size_t)kk);
        *out++ = '.';
        out = pp_append(out, digits + kk, (size_t)(len - kk));
    } else if (least < kk && kk <= 0) {
        out = pp_append(out, "0.", 2);
        out = pp_append_zeros(out, -kk);
        out = pp_append(out, digits, (size_t)len);
    } else {
        *out++ = digits[0];
        if (len > 1) {
            *out++ = '.';
            out = pp_append(out, digits + 1, (size_t)(len - 1));
        }
        out = pp_append_exponent(out, kk - 1);
    }
    *out = '\0';
    return (size_t)(out - text);
}

/* Integers */

size_t pp_u64_text(uint64_t value, char *text) {
    char reversed[24];
    size_t len = 0;
    do {
        reversed[len++] = (char)('0' + value % 10);
        value /= 10;
    } while (value != 0);
    for (size_t i = 0; i < len; i++) {
        text[i] = reversed[len - 1 - i];
    }
    text[len] = '\0';
    return len;
}

size_t pp_i64_text(int64_t value, char *text) {
    if (value >= 0) {
        return pp_u64_text((uint64_t)value, text);
    }
    text[0] = '-';
    return pp_u64_text(0 - (uint64_t)value, text + 1) + 1;
}

/** Divides the 128-bit number of the `high` and the `low` halves by 10, and gets the remainder. */
static unsigned pp_divide_u128(uint64_t *high, uint64_t *low) {
    uint64_t rest = *high % 10;
    *high /= 10;
    uint64_t result = 0;
    for (int shift = 60; shift >= 0; shift -= 4) {
        rest = (rest << 4) | ((*low >> shift) & 0xF);
        result = (result << 4) | (rest / 10);
        rest %= 10;
    }
    *low = result;
    return (unsigned)rest;
}

size_t pp_u128_text(pp_u128 value, char *text) {
    char reversed[48];
    size_t len = 0;
    do {
        reversed[len++] = (char)('0' + pp_divide_u128(&value.high, &value.low));
    } while (value.high != 0 || value.low != 0);
    for (size_t i = 0; i < len; i++) {
        text[i] = reversed[len - 1 - i];
    }
    text[len] = '\0';
    return len;
}

size_t pp_i128_text(pp_i128 value, char *text) {
    pp_u128 magnitude = {value.low, (uint64_t)value.high};
    if (value.high >= 0) {
        return pp_u128_text(magnitude, text);
    }
    magnitude.low = ~magnitude.low + 1;
    magnitude.high = ~magnitude.high + (magnitude.low == 0 ? 1 : 0);
    text[0] = '-';
    return pp_u128_text(magnitude, text + 1) + 1;
}

/**
 * Parses the decimal digits of the `len` `text` with an optional minus sign.
 *
 * - A `-` is allowed only when `is_signed`, and a leading `+` is rejected.
 * - The magnitude is the 128 bits of the `high` and the `low` halves, and is false on overflow.
 */
static bool pp_parse_digits(
    const char *text,
    size_t len,
    bool is_signed,
    bool *is_negative,
    uint64_t *high,
    uint64_t *low
) {
    *is_negative = false;
    *high = 0;
    *low = 0;
    size_t i = 0;
    if (len > 0 && is_signed && text[0] == '-') {
        *is_negative = true;
        i = 1;
    }
    if (i == len) {
        return false;
    }
    for (; i < len; i++) {
        if (text[i] < '0' || text[i] > '9') {
            return false;
        }
        uint64_t digit = (uint64_t)(text[i] - '0');
        uint64_t low_hi = *low >> 32;
        uint64_t low_lo = *low & 0xFFFFFFFFU;
        uint64_t lo = low_lo * 10 + digit;
        uint64_t mid = low_hi * 10 + (lo >> 32);
        if (*high > (UINT64_MAX - (mid >> 32)) / 10) {
            return false;
        }
        *high = *high * 10 + (mid >> 32);
        *low = (mid << 32) | (lo & 0xFFFFFFFFU);
    }
    return true;
}

bool pp_parse_u64(const char *text, size_t len, uint64_t *value) {
    bool is_negative;
    uint64_t high;
    if (!pp_parse_digits(text, len, false, &is_negative, &high, value)) {
        return false;
    }
    return high == 0;
}

bool pp_parse_i64(const char *text, size_t len, int64_t *value) {
    bool is_negative;
    uint64_t high;
    uint64_t low;
    if (!pp_parse_digits(text, len, true, &is_negative, &high, &low) || high != 0) {
        return false;
    }
    if (is_negative) {
        if (low > (uint64_t)INT64_MAX + 1) {
            return false;
        }
        *value = low == (uint64_t)INT64_MAX + 1 ? INT64_MIN : -(int64_t)low;
    } else {
        if (low > (uint64_t)INT64_MAX) {
            return false;
        }
        *value = (int64_t)low;
    }
    return true;
}

bool pp_parse_u128(const char *text, size_t len, pp_u128 *value) {
    bool is_negative;
    return pp_parse_digits(text, len, false, &is_negative, &value->high, &value->low);
}

bool pp_parse_i128(const char *text, size_t len, pp_i128 *value) {
    bool is_negative;
    uint64_t high;
    uint64_t low;
    if (!pp_parse_digits(text, len, true, &is_negative, &high, &low)) {
        return false;
    }
    uint64_t limit = (uint64_t)1 << 63;
    if (is_negative) {
        if (high > limit || (high == limit && low != 0)) {
            return false;
        }
        low = ~low + 1;
        high = ~high + (low == 0 ? 1 : 0);
    } else if (high >= limit) {
        return false;
    }
    value->low = low;
    memcpy(&value->high, &high, sizeof high);
    return true;
}

/* Base 64 */

/** The alphabet of base 64, with `+` and `/`. */
static const char pp_base64_alphabet[] =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

size_t pp_base64_len(size_t len) {
    return (len + 2) / 3 * 4;
}

void pp_base64_encode(const uint8_t *bytes, size_t len, char *text) {
    for (size_t i = 0; i < len; i += 3) {
        size_t chunk = len - i < 3 ? len - i : 3;
        uint32_t n = (uint32_t)bytes[i] << 16;
        if (chunk > 1) {
            n |= (uint32_t)bytes[i + 1] << 8;
        }
        if (chunk > 2) {
            n |= bytes[i + 2];
        }
        for (size_t k = 0; k < 4; k++) {
            char c = '=';
            if (k <= chunk) {
                c = pp_base64_alphabet[(n >> (18 - 6 * k)) & 0x3F];
            }
            *text++ = c;
        }
    }
}

/** Gets the 6 bits of the base-64 character `c`, or -1. */
static int pp_sextet(char c) {
    if (c >= 'A' && c <= 'Z') {
        return c - 'A';
    }
    if (c >= 'a' && c <= 'z') {
        return c - 'a' + 26;
    }
    if (c >= '0' && c <= '9') {
        return c - '0' + 52;
    }
    if (c == '+') {
        return 62;
    }
    return c == '/' ? 63 : -1;
}

bool pp_base64_decode(const char *text, size_t len, uint8_t *bytes, size_t *bytes_len) {
    *bytes_len = 0;
    if (len % 4 != 0) {
        return false;
    }
    for (size_t i = 0; i < len; i += 4) {
        size_t padding = 0;
        while (padding < 4 && text[i + 3 - padding] == '=') {
            padding++;
        }
        if (padding > 2 || (padding > 0 && i + 4 != len)) {
            return false;
        }
        uint32_t n = 0;
        for (size_t k = 0; k < 4 - padding; k++) {
            int sextet = pp_sextet(text[i + k]);
            if (sextet < 0) {
                return false;
            }
            n = (n << 6) | (uint32_t)sextet;
        }
        n <<= 6 * padding;
        uint8_t decoded[3] = {(uint8_t)(n >> 16), (uint8_t)(n >> 8), (uint8_t)n};
        size_t count = 3 - padding;
        for (size_t k = count; k < 3; k++) {
            if (decoded[k] != 0) {
                return false;
            }
        }
        memcpy(bytes + *bytes_len, decoded, count);
        *bytes_len += count;
    }
    return true;
}

/* Dates */

/** Gets the year, the month and the day of the `days` since 1970-01-01. */
static void pp_civil_from_days(int64_t days, int64_t *year, unsigned *month, unsigned *day) {
    days += 719468;
    int64_t era = (days >= 0 ? days : days - 146096) / 146097;
    int64_t day_of_era = days - era * 146097;
    int64_t year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146096) / 365;
    int64_t day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    int64_t shifted_month = (5 * day_of_year + 2) / 153;
    *day = (unsigned)(day_of_year - (153 * shifted_month + 2) / 5 + 1);
    *month = (unsigned)(shifted_month < 10 ? shifted_month + 3 : shifted_month - 9);
    *year = year_of_era + era * 400 + (*month <= 2 ? 1 : 0);
}

/** Gets the days since 1970-01-01 of the `year`, the `month` and the `day`. */
static int64_t pp_days_from_civil(int64_t year, unsigned month, unsigned day) {
    year -= month <= 2 ? 1 : 0;
    int64_t era = (year >= 0 ? year : year - 399) / 400;
    int64_t year_of_era = year - era * 400;
    int64_t m = month;
    int64_t day_of_year = (153 * (m > 2 ? m - 3 : m + 9) + 2) / 5 + (int64_t)day - 1;
    int64_t day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    return era * 146097 + day_of_era - 719468;
}

size_t pp_date_text(pp_date date, char *text) {
    int64_t year;
    unsigned month;
    unsigned day;
    pp_civil_from_days(date, &year, &month, &day);
    if (year >= 0 && year <= 9999) {
        return (size_t)snprintf(text, PP_TEXT_SIZE, "%04d-%02u-%02u", (int)year, month, day);
    }
    char sign = year < 0 ? '-' : '+';
    long long magnitude = year < 0 ? -(long long)year : (long long)year;
    return (size_t)snprintf(text, PP_TEXT_SIZE, "%c%04lld-%02u-%02u", sign, magnitude, month, day);
}

/** Parses the `len` digits of the `text`, which are at least 1. */
static bool pp_parse_small(const char *text, size_t len, uint32_t *value) {
    *value = 0;
    if (len == 0 || len > 9) {
        return false;
    }
    for (size_t i = 0; i < len; i++) {
        if (text[i] < '0' || text[i] > '9') {
            return false;
        }
        *value = *value * 10 + (uint32_t)(text[i] - '0');
    }
    return true;
}

bool pp_parse_date(const char *text, size_t len, pp_date *date) {
    int sign = 0;
    if (len > 0 && (text[0] == '-' || text[0] == '+')) {
        sign = text[0] == '-' ? -1 : 1;
        text++;
        len--;
    }
    const char *dash = memchr(text, '-', len);
    if (dash == NULL) {
        return false;
    }
    size_t year_len = (size_t)(dash - text);
    if (len != year_len + 6 || text[year_len + 3] != '-') {
        return false;
    }
    uint32_t year_digits;
    uint32_t month;
    uint32_t day;
    if (year_len < 4 || year_len > 7 || (year_len > 4 && text[0] == '0') ||
        !pp_parse_small(text, year_len, &year_digits) ||
        !pp_parse_small(text + year_len + 1, 2, &month) ||
        !pp_parse_small(text + year_len + 4, 2, &day)) {
        return false;
    }
    int64_t year = (sign == 0 ? 1 : sign) * (int64_t)year_digits;
    if ((sign != 0) == (year >= 0 && year <= 9999)) {
        return false;
    }
    static const unsigned days_in_month[] = {31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31};
    if (month < 1 || month > 12 || day == 0) {
        return false;
    }
    bool is_leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    unsigned most = month == 2 && is_leap ? 29 : days_in_month[month - 1];
    if (day > most) {
        return false;
    }
    int64_t days = pp_days_from_civil(year, month, day);
    if (days < INT32_MIN || days > INT32_MAX) {
        return false;
    }
    *date = (pp_date)days;
    return true;
}

/* Times of Day */

size_t pp_time_of_day_text(pp_timeofday time, char *text) {
    uint64_t seconds = time / 1000000000U;
    unsigned nanos = (unsigned)(time % 1000000000U);
    unsigned hour = (unsigned)(seconds / 3600);
    unsigned minute = (unsigned)(seconds / 60 % 60);
    unsigned second = (unsigned)(seconds % 60);
    int len = snprintf(text, PP_TEXT_SIZE, "%02u:%02u:%02u", hour, minute, second);
    if (nanos != 0) {
        len += snprintf(text + len, PP_TEXT_SIZE - (size_t)len, ".%09u", nanos);
        while (text[len - 1] == '0') {
            len--;
        }
        text[len] = '\0';
    }
    return (size_t)len;
}

bool pp_parse_time_of_day(const char *text, size_t len, pp_timeofday *time) {
    const char *dot = memchr(text, '.', len);
    size_t time_len = dot == NULL ? len : (size_t)(dot - text);
    uint32_t hour;
    uint32_t minute;
    uint32_t second;
    if (time_len != 8 || text[2] != ':' || text[5] != ':' || !pp_parse_small(text, 2, &hour) ||
        !pp_parse_small(text + 3, 2, &minute) || !pp_parse_small(text + 6, 2, &second)) {
        return false;
    }
    uint32_t nanos = 0;
    if (dot != NULL) {
        size_t fraction_len = len - time_len - 1;
        if (!pp_parse_small(dot + 1, fraction_len, &nanos)) {
            return false;
        }
        for (size_t i = fraction_len; i < 9; i++) {
            nanos *= 10;
        }
    }
    if (hour >= 24 || minute >= 60 || second >= 60) {
        return false;
    }
    *time = ((uint64_t)hour * 3600 + (uint64_t)minute * 60 + second) * 1000000000U + nanos;
    return true;
}

/* UUIDs */

size_t pp_uuid_text(const pp_uuid *uuid, char *text) {
    static const char hex[] = "0123456789abcdef";
    size_t len = 0;
    for (size_t i = 0; i < 16; i++) {
        if (i == 4 || i == 6 || i == 8 || i == 10) {
            text[len++] = '-';
        }
        text[len++] = hex[uuid->bytes[i] >> 4];
        text[len++] = hex[uuid->bytes[i] & 0xF];
    }
    text[len] = '\0';
    return len;
}

/** Gets the value of the hex digit `c`, or -1. */
static int pp_hex_digit(char c) {
    if (c >= '0' && c <= '9') {
        return c - '0';
    }
    if (c >= 'a' && c <= 'f') {
        return c - 'a' + 10;
    }
    if (c >= 'A' && c <= 'F') {
        return c - 'A' + 10;
    }
    return -1;
}

/** Checks if the `text` starts with `urn:uuid:`, in any case. */
static bool pp_is_urn(const char *text) {
    static const char prefix[] = "urn:uuid:";
    for (size_t i = 0; i < sizeof prefix - 1; i++) {
        char c = text[i];
        if (c >= 'A' && c <= 'Z') {
            c = (char)(c - 'A' + 'a');
        }
        if (c != prefix[i]) {
            return false;
        }
    }
    return true;
}

bool pp_parse_uuid(const char *text, size_t len, pp_uuid *uuid) {
    bool is_hyphenated = true;
    if (len == 45 && pp_is_urn(text)) {
        text += 9;
        len -= 9;
    } else if (len == 38 && text[0] == '{' && text[37] == '}') {
        text++;
        len -= 2;
    } else if (len == 32) {
        is_hyphenated = false;
    }
    if (is_hyphenated &&
        (len != 36 || text[8] != '-' || text[13] != '-' || text[18] != '-' || text[23] != '-')) {
        return false;
    }
    size_t at = 0;
    for (size_t i = 0; i < 16; i++) {
        if (is_hyphenated && (at == 8 || at == 13 || at == 18 || at == 23)) {
            at++;
        }
        int high = pp_hex_digit(text[at]);
        int low = pp_hex_digit(text[at + 1]);
        if (high < 0 || low < 0) {
            return false;
        }
        uuid->bytes[i] = (uint8_t)(high << 4 | low);
        at += 2;
    }
    return true;
}

/* Numbers */

/** The powers of 10 that are exact in a `double`. */
static const double pp_exact_powers[] = {
    1e0,  1e1,  1e2,  1e3,  1e4,  1e5,  1e6,  1e7,  1e8,  1e9,  1e10, 1e11,
    1e12, 1e13, 1e14, 1e15, 1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22,
};

/** Gets the exponent of the `len` `text` after its `e`, which is as large as it needs to be. */
static long long pp_parse_exponent(const char *text, size_t len) {
    bool is_negative = len > 0 && text[0] == '-';
    size_t i = len > 0 && (text[0] == '-' || text[0] == '+') ? 1 : 0;
    long long exponent = 0;
    for (; i < len; i++) {
        if (exponent < 1000000000) {
            exponent = exponent * 10 + (text[i] - '0');
        }
    }
    return is_negative ? -exponent : exponent;
}

/**
 * Parses the `len` `text` of a JSON number without its sign, as a `mantissa` times 10 to a power.
 *
 * Fails when there are more than 19 digits after the leading zeros.
 */
static bool pp_parse_mantissa(const char *text, size_t len, uint64_t *mantissa, long long *power) {
    *mantissa = 0;
    *power = 0;
    int digits = 0;
    bool is_fraction = false;
    size_t i = 0;
    for (; i < len && text[i] != 'e' && text[i] != 'E'; i++) {
        if (text[i] == '.') {
            is_fraction = true;
            continue;
        }
        if (*mantissa != 0 || text[i] != '0') {
            if (++digits > 19) {
                return false;
            }
            *mantissa = *mantissa * 10 + (uint64_t)(text[i] - '0');
        }
        *power -= is_fraction ? 1 : 0;
    }
    *power += i < len ? pp_parse_exponent(text + i + 1, len - i - 1) : 0;
    return true;
}

/**
 * Parses the `len` `text` of a JSON number with one exact multiply or divide, when it can.
 *
 * - A mantissa up to 2^53 and a power of 10 up to 10^22 are exact in a `double`.
 * - So their product or quotient is rounded once, to the closest `value`, as Clinger showed.
 * - This needs the math of a `double` to round to a `double`, and not to a wider type.
 */
static bool pp_parse_exact(const char *text, size_t len, double *value) {
    bool is_negative = text[0] == '-';
    size_t sign = is_negative ? 1 : 0;
    uint64_t mantissa;
    long long power;
    if (FLT_EVAL_METHOD != 0 || !pp_parse_mantissa(text + sign, len - sign, &mantissa, &power)) {
        return false;
    }
    double result = 0;
    if (mantissa != 0) {
        if (mantissa > (uint64_t)1 << 53 || power < -22 || power > 22) {
            return false;
        }
        double digits = (double)mantissa;
        result = power < 0 ? digits / pp_exact_powers[-power] : digits * pp_exact_powers[power];
    }
    *value = is_negative ? -result : result;
    return true;
}

/**
 * Parses the `len` `text` of a JSON number to the closest `value`, with `strtod`.
 *
 * The `strtod` gets the digits without the `.`, so the decimal point of the locale doesn't matter.
 */
static pp_error pp_parse_rounded(const char *text, size_t len, double *value) {
    char buffer[256];
    char *copy = len + 32 <= sizeof buffer ? buffer : malloc(len + 32);
    if (copy == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    size_t at = 0;
    size_t i = 0;
    long long fraction = -1;
    for (; i < len && text[i] != 'e' && text[i] != 'E'; i++) {
        if (text[i] == '.') {
            fraction = 0;
        } else {
            copy[at++] = text[i];
            fraction += fraction >= 0 && fraction < 1000000000 ? 1 : 0;
        }
    }
    long long exponent = i < len ? pp_parse_exponent(text + i + 1, len - i - 1) : 0;
    exponent -= fraction > 0 ? fraction : 0;
    copy[at++] = 'e';
    (void)pp_i64_text(exponent, copy + at);
    *value = strtod(copy, NULL);
    if (copy != buffer) {
        free(copy);
    }
    return isinf(*value) ? PP_ERROR_JSON_VALUE : PP_OK;
}

pp_error pp_parse_double(const char *text, size_t len, double *value) {
    return pp_parse_exact(text, len, value) ? PP_OK : pp_parse_rounded(text, len, value);
}
