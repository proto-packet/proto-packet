#include "pp_json.h"

#include <stdio.h>
#include <stdlib.h>

/* 128-bit Integers */

static pp_u128 pp_u128_of(uint64_t low) {
    pp_u128 value = {low, 0};
    return value;
}

static bool pp_u128_is_zero(pp_u128 value) {
    return (value.low | value.high) == 0;
}

static int pp_u128_compare(pp_u128 a, pp_u128 b) {
    if (a.high != b.high) {
        return a.high < b.high ? -1 : 1;
    }
    if (a.low != b.low) {
        return a.low < b.low ? -1 : 1;
    }
    return 0;
}

/** Shifts the `value` left by the `bits`, which are less than 128. */
static pp_u128 pp_u128_shl(pp_u128 value, unsigned bits) {
    pp_u128 result = value;
    if (bits >= 64) {
        result.high = value.low << (bits - 64);
        result.low = 0;
    } else if (bits > 0) {
        result.high = (value.high << bits) | (value.low >> (64 - bits));
        result.low = value.low << bits;
    }
    return result;
}

/** Shifts the `value` right by the `bits`, which are less than 128. */
static pp_u128 pp_u128_shr(pp_u128 value, unsigned bits) {
    pp_u128 result = value;
    if (bits >= 64) {
        result.low = value.high >> (bits - 64);
        result.high = 0;
    } else if (bits > 0) {
        result.low = (value.low >> bits) | (value.high << (64 - bits));
        result.high = value.high >> bits;
    }
    return result;
}

/** Gets the low `bits` of the `value`, which are from 1 to 128. */
static pp_u128 pp_u128_low_bits(pp_u128 value, unsigned bits) {
    if (bits >= 128) {
        return value;
    }
    if (bits >= 64) {
        value.high &= bits == 64 ? 0 : UINT64_MAX >> (128 - bits);
        return value;
    }
    value.high = 0;
    value.low &= UINT64_MAX >> (64 - bits);
    return value;
}

static pp_u128 pp_u128_add_small(pp_u128 value, uint64_t n) {
    pp_u128 sum = {value.low + n, value.high};
    sum.high += sum.low < value.low ? 1 : 0;
    return sum;
}

/** Gets the two's complement negation of the `value`. */
static pp_u128 pp_u128_negate(pp_u128 value) {
    pp_u128 negation = {~value.low + 1, ~value.high + (value.low == 0 ? 1 : 0)};
    return negation;
}

/** Gets the number of bits up to the highest 1 bit, which is 0 for 0. */
static unsigned pp_u128_bit_len(pp_u128 value) {
    unsigned len = value.high != 0 ? 64 : 0;
    for (uint64_t top = value.high != 0 ? value.high : value.low; top != 0; top >>= 1) {
        len++;
    }
    return len;
}

/** Multiplies the `value` by the `factor` and adds the `addend`, and checks that it fits. */
static bool pp_u128_mul_add(pp_u128 *value, uint32_t factor, uint32_t addend) {
    uint64_t words[2] = {value->low, value->high};
    uint64_t carry = addend;
    for (size_t i = 0; i < 2; i++) {
        uint64_t low = (words[i] & UINT32_MAX) * factor + carry;
        uint64_t high = (words[i] >> 32) * factor + (low >> 32);
        words[i] = (low & UINT32_MAX) | (high << 32);
        carry = high >> 32;
    }
    value->low = words[0];
    value->high = words[1];
    return carry == 0;
}

/** Gets 10 to the `exp`, which is at most 38. */
static pp_u128 pp_pow10(unsigned exp) {
    pp_u128 power = pp_u128_of(1);
    for (unsigned i = 0; i < exp; i++) {
        (void)pp_u128_mul_add(&power, 10, 0);
    }
    return power;
}

/* Big Integers */

/** The limbs of each integer of the math of the shortest text of an `f128`. */
#define PP_BIG_LIMBS 768

/** The limbs needed when parsing an `f128` decimal with up to `PP_DECIMAL_DIGITS` digits. */
#define PP_BIG_PARSE_LIMBS 1800

/**
 * An unsigned integer of any size, for the exact math of the decimal text of large numbers.
 *
 * - The limbs are little-endian, and the last one is never 0, so 0 has no limbs.
 * - The limbs are memory of its owner, and a limb past the `capacity` is lost.
 */
typedef struct pp_big {
    uint32_t *limbs;
    size_t len;
    size_t capacity;
} pp_big;

/**
 * Removes the zero limbs at the end.
 *
 * - The analyzer loses the `capacity` that bounds the `len` across calls, so its check is off.
 */
static void pp_big_trim(pp_big *big) {
    // NOLINTNEXTLINE(clang-analyzer-security.ArrayBound)
    while (big->len > 0 && big->limbs[big->len - 1] == 0) {
        big->len--;
    }
}

static void pp_big_push(pp_big *big, uint32_t limb) {
    if (big->len < big->capacity) {
        big->limbs[big->len++] = limb;
    }
}

static void pp_big_set_u128(pp_big *big, pp_u128 value) {
    big->len = 0;
    pp_big_push(big, (uint32_t)value.low);
    pp_big_push(big, (uint32_t)(value.low >> 32));
    pp_big_push(big, (uint32_t)value.high);
    pp_big_push(big, (uint32_t)(value.high >> 32));
    pp_big_trim(big);
}

static void pp_big_copy(pp_big *big, const pp_big *from) {
    big->len = from->len < big->capacity ? from->len : big->capacity;
    if (big->len > 0) {
        memcpy(big->limbs, from->limbs, big->len * sizeof *big->limbs);
    }
}

/** Gets the number of bits up to the highest 1 bit, which is 0 for 0. */
static uint64_t pp_big_bit_len(const pp_big *big) {
    if (big->len == 0) {
        return 0;
    }
    uint64_t len = (uint64_t)(big->len - 1) * 32;
    for (uint32_t top = big->limbs[big->len - 1]; top != 0; top >>= 1) {
        len++;
    }
    return len;
}

static int pp_big_compare(const pp_big *a, const pp_big *b) {
    if (a->len != b->len) {
        return a->len < b->len ? -1 : 1;
    }
    for (size_t i = a->len; i > 0; i--) {
        if (a->limbs[i - 1] != b->limbs[i - 1]) {
            return a->limbs[i - 1] < b->limbs[i - 1] ? -1 : 1;
        }
    }
    return 0;
}

/** Multiplies the integer by the `factor` and adds the `addend`. */
static void pp_big_mul_add(pp_big *big, uint32_t factor, uint32_t addend) {
    uint64_t carry = addend;
    for (size_t i = 0; i < big->len; i++) {
        uint64_t product = (uint64_t)big->limbs[i] * factor + carry;
        big->limbs[i] = (uint32_t)product;
        carry = product >> 32;
    }
    if (carry != 0) {
        pp_big_push(big, (uint32_t)carry);
    }
    pp_big_trim(big);
}

/** Multiplies the integer by 10 to the `exp`. */
static void pp_big_mul_pow10(pp_big *big, uint64_t exp) {
    static const uint32_t powers[9] = {
        1,
        10,
        100,
        1000,
        10000,
        100000,
        1000000,
        10000000,
        100000000,
    };
    for (; exp >= 9; exp -= 9) {
        pp_big_mul_add(big, 1000000000, 0);
    }
    pp_big_mul_add(big, powers[exp], 0);
}

/** Divides the integer by the `divisor`, which isn't 0, and gets the remainder. */
static uint32_t pp_big_div_small(pp_big *big, uint32_t divisor) {
    uint64_t rest = 0;
    for (size_t i = big->len; i > 0; i--) {
        uint64_t value = (rest << 32) | big->limbs[i - 1];
        big->limbs[i - 1] = (uint32_t)(value / divisor);
        rest = value % divisor;
    }
    pp_big_trim(big);
    return (uint32_t)rest;
}

/** Shifts the integer left by the `bits`. */
static void pp_big_shl(pp_big *big, uint64_t bits) {
    if (big->len == 0) {
        return;
    }
    unsigned shift = (unsigned)(bits % 32);
    if (shift != 0) {
        uint32_t carry = 0;
        for (size_t i = 0; i < big->len; i++) {
            uint32_t next = big->limbs[i] >> (32 - shift);
            big->limbs[i] = (big->limbs[i] << shift) | carry;
            carry = next;
        }
        if (carry != 0) {
            pp_big_push(big, carry);
        }
    }
    size_t limbs = bits / 32 < big->capacity ? (size_t)(bits / 32) : big->capacity;
    size_t len = big->len < big->capacity - limbs ? big->len : big->capacity - limbs;
    if (len > 0) {
        memmove(big->limbs + limbs, big->limbs, len * sizeof *big->limbs);
    }
    if (limbs > 0) {
        memset(big->limbs, 0, limbs * sizeof *big->limbs);
    }
    big->len = len == 0 ? 0 : len + limbs;
    pp_big_trim(big);
}

/** Shifts the integer right by one bit. */
static void pp_big_shr1(pp_big *big) {
    uint32_t carry = 0;
    for (size_t i = big->len; i > 0; i--) {
        uint32_t next = big->limbs[i - 1] << 31;
        big->limbs[i - 1] = (big->limbs[i - 1] >> 1) | carry;
        carry = next;
    }
    pp_big_trim(big);
}

/** Adds the `other` integer to this one. */
static void pp_big_add(pp_big *big, const pp_big *other) {
    size_t n = big->len > other->len ? big->len : other->len;
    if (n > big->capacity) {
        n = big->capacity;
    }
    uint64_t carry = 0;
    for (size_t i = 0; i < n; i++) {
        uint64_t a = i < big->len ? big->limbs[i] : 0;
        uint64_t b = i < other->len ? other->limbs[i] : 0;
        uint64_t sum = a + b + carry;
        big->limbs[i] = (uint32_t)sum;
        carry = sum >> 32;
    }
    big->len = n;
    if (carry != 0) {
        pp_big_push(big, (uint32_t)carry);
    }
    pp_big_trim(big);
}

/** Subtracts the `other` integer, which isn't more than this one. */
static void pp_big_sub(pp_big *big, const pp_big *other) {
    uint64_t borrow = 0;
    for (size_t i = 0; i < big->len && (i < other->len || borrow != 0); i++) {
        uint64_t subtrahend = (i < other->len ? other->limbs[i] : 0) + borrow;
        borrow = big->limbs[i] < subtrahend ? 1 : 0;
        big->limbs[i] = (uint32_t)(big->limbs[i] + (borrow << 32) - subtrahend);
    }
    pp_big_trim(big);
}

/**
 * Divides the integer by the `divisor`, and gets the quotient and leaves the remainder.
 *
 * - The `divisor` isn't 0, and the quotient is less than `2^128`.
 * - The `shifted` integer is memory for the `divisor` shifted left by up to 127 bits.
 * - It is a long division of one bit at a time, which is fast for a short quotient.
 */
static pp_u128 pp_big_div(pp_big *big, const pp_big *divisor, pp_big *shifted) {
    pp_u128 quotient = {0, 0};
    if (pp_big_compare(big, divisor) < 0) {
        return quotient;
    }
    uint64_t shift = pp_big_bit_len(big) - pp_big_bit_len(divisor);
    pp_big_copy(shifted, divisor);
    pp_big_shl(shifted, shift);
    for (uint64_t bit = shift + 1; bit > 0; bit--) {
        if (pp_big_compare(big, shifted) >= 0) {
            pp_big_sub(big, shifted);
            if (bit - 1 < 64) {
                quotient.low |= UINT64_C(1) << (bit - 1);
            } else if (bit - 1 < 128) {
                quotient.high |= UINT64_C(1) << (bit - 65);
            }
        }
        pp_big_shr1(shifted);
    }
    return quotient;
}

/** Sets the integer to the `len` decimal `digits`, which are all ASCII digits. */
static void pp_big_set_digits(pp_big *big, const char *digits, size_t len) {
    big->len = 0;
    for (size_t i = 0; i < len; i += 9) {
        size_t end = len - i < 9 ? len : i + 9;
        uint32_t part = 0;
        uint32_t scale = 1;
        for (size_t j = i; j < end; j++) {
            part = part * 10 + (uint32_t)(digits[j] - '0');
            scale *= 10;
        }
        pp_big_mul_add(big, scale, part);
    }
}

/* Decimals */

/** The maximum exact significant digits retained before folding remaining digits into a sticky digit. */
#define PP_DECIMAL_DIGITS 11600

/** The largest exponent of a parsed number, which any larger one is clamped to. */
#define PP_DECIMAL_MAX_EXP INT64_C(1000000)

/** The bound on the raw parsed exponent before adding the decimal-point shift. */
#define PP_DECIMAL_MAX_RAW_EXP INT64_C(1000000000000)

/**
 * A decimal number, equal to its `digits` times 10 to the `exp`.
 *
 * The digits are ASCII, with no zeros at either end, so 0 has no digits.
 */
typedef struct pp_decimal_number {
    bool is_negative;
    char *digits;
    size_t len;
    int64_t exp;
} pp_decimal_number;

/** Gets the exponent of the first digit in scientific notation. (ex: 2 for `123`) */
static int64_t pp_sci_exp(const pp_decimal_number *decimal) {
    return decimal->exp + (int64_t)decimal->len - 1;
}

/** Checks if the `c` is an ASCII digit. */
static bool pp_is_digit(char c) {
    return c >= '0' && c <= '9';
}

/** Clamps a non-negative `size_t` value to `PP_DECIMAL_MAX_RAW_EXP`. */
static int64_t pp_clamp_shift(size_t value) {
    return value > (size_t)PP_DECIMAL_MAX_RAW_EXP ? PP_DECIMAL_MAX_RAW_EXP : (int64_t)value;
}

/**
 * Parses the exponent at the `i` of the `text`, which is at its end when there is none.
 *
 * An exponent past `PP_DECIMAL_MAX_RAW_EXP` is clamped before adding the decimal-point shift.
 */
static bool pp_parse_exp(const char *text, size_t len, size_t i, int64_t *exp) {
    *exp = 0;
    if (i == len) {
        return true;
    }
    if (text[i] != 'e' && text[i] != 'E') {
        return false;
    }
    i++;
    bool is_negative = i < len && text[i] == '-';
    i += i < len && (text[i] == '-' || text[i] == '+') ? 1 : 0;
    size_t start = i;
    for (; i < len && pp_is_digit(text[i]); i++) {
        *exp = *exp * 10 + (text[i] - '0');
        *exp = *exp > PP_DECIMAL_MAX_RAW_EXP ? PP_DECIMAL_MAX_RAW_EXP : *exp;
    }
    *exp = is_negative ? -*exp : *exp;
    return i > start && i == len;
}

/**
 * Parses the `text` of a number into `decimal`, whose `digits` buffer holds `PP_DECIMAL_DIGITS + 1`.
 *
 * - The text is an optional `-`, digits, an optional `.` and digits, and an optional exponent.
 * - Leading and trailing zeros are trimmed on the input slices before copying.
 * - Significant digits past `PP_DECIMAL_DIGITS` fold into a trailing sticky `'1'`.
 */
static bool pp_decimal_parse(const char *text, size_t len, pp_decimal_number *decimal) {
    size_t i = len > 0 && text[0] == '-' ? 1 : 0;
    decimal->is_negative = i == 1;
    decimal->len = 0;
    decimal->exp = 0;
    size_t int_begin = i;
    while (i < len && pp_is_digit(text[i])) {
        i++;
    }
    size_t int_len = i - int_begin;
    if (int_len == 0) {
        return false;
    }
    const char *integer = text + int_begin;
    const char *fraction = text + i;
    size_t frac_len = 0;
    if (i < len && text[i] == '.') {
        i++;
        size_t frac_begin = i;
        while (i < len && pp_is_digit(text[i])) {
            i++;
        }
        frac_len = i - frac_begin;
        if (frac_len == 0) {
            return false;
        }
        fraction = text + frac_begin;
    }
    int64_t raw_exp;
    if (!pp_parse_exp(text, len, i, &raw_exp)) {
        return false;
    }

    size_t int_start = 0;
    while (int_start < int_len && integer[int_start] == '0') {
        int_start++;
    }
    size_t frac_end = frac_len;
    while (frac_end > 0 && fraction[frac_end - 1] == '0') {
        frac_end--;
    }

    const char *head = NULL;
    size_t head_len = 0;
    const char *tail = NULL;
    size_t tail_len = 0;
    int64_t shift = 0;
    if (int_start < int_len) {
        if (frac_end > 0) {
            head = integer + int_start;
            head_len = int_len - int_start;
            tail = fraction;
            tail_len = frac_end;
            shift = -pp_clamp_shift(frac_end);
        } else {
            size_t int_end = int_len;
            while (int_end > int_start && integer[int_end - 1] == '0') {
                int_end--;
            }
            head = integer + int_start;
            head_len = int_end - int_start;
            shift = pp_clamp_shift(int_len - int_end);
        }
    } else if (frac_end > 0) {
        size_t frac_start = 0;
        while (frac_start < frac_end && fraction[frac_start] == '0') {
            frac_start++;
        }
        head = fraction + frac_start;
        head_len = frac_end - frac_start;
        shift = -pp_clamp_shift(frac_end);
    } else {
        return true;
    }

    size_t total_len = head_len + tail_len;
    int64_t extra_exp = 0;
    if (total_len <= PP_DECIMAL_DIGITS) {
        memcpy(decimal->digits, head, head_len);
        if (tail_len > 0) {
            memcpy(decimal->digits + head_len, tail, tail_len);
        }
        decimal->len = total_len;
    } else {
        size_t take_head = head_len < PP_DECIMAL_DIGITS ? head_len : PP_DECIMAL_DIGITS;
        memcpy(decimal->digits, head, take_head);
        size_t take_tail = PP_DECIMAL_DIGITS - take_head;
        if (take_tail > 0) {
            memcpy(decimal->digits + take_head, tail, take_tail);
        }
        decimal->digits[PP_DECIMAL_DIGITS] = '1';
        decimal->len = PP_DECIMAL_DIGITS + 1;
        extra_exp = pp_clamp_shift(total_len - (PP_DECIMAL_DIGITS + 1));
    }
    int64_t net_exp = raw_exp + shift + extra_exp;
    if (net_exp > PP_DECIMAL_MAX_EXP) {
        net_exp = PP_DECIMAL_MAX_EXP;
    } else if (net_exp < -PP_DECIMAL_MAX_EXP) {
        net_exp = -PP_DECIMAL_MAX_EXP;
    }
    decimal->exp = net_exp;
    return true;
}

/** Appends the `len` bytes of the `text` at the `out`, and gets the end. */
static char *pp_append(char *out, const char *text, size_t len) {
    memcpy(out, text, len);
    return out + len;
}

/** Appends the `count` zeros at the `out`, and gets the end. */
static char *pp_append_zeros(char *out, int64_t count) {
    for (int64_t i = 0; i < count; i++) {
        *out++ = '0';
    }
    return out;
}

/**
 * Writes the text of the `decimal` of at most 36 digits, laid out like a `double` in JSON.
 *
 * - A number with its first digit from `1e-5` to `1e15` has no exponent. (ex: `0.00125`)
 * - A whole number of those ends with `.0`, and so does 0. (ex: `1200.0`)
 * - Any other number has one digit before the point and an exponent. (ex: `1.5e+16`)
 */
static size_t pp_decimal_text(const pp_decimal_number *decimal, char *text) {
    char *out = text;
    if (decimal->is_negative) {
        *out++ = '-';
    }
    const char *digits = decimal->digits;
    size_t len = decimal->len;
    int64_t sci_exp = pp_sci_exp(decimal);
    if (len == 0) {
        out = pp_append(out, "0.0", 3);
    } else if (sci_exp >= -5 && sci_exp <= 15) {
        if (decimal->exp >= 0) {
            out = pp_append(out, digits, len);
            out = pp_append_zeros(out, decimal->exp);
            out = pp_append(out, ".0", 2);
        } else if (sci_exp >= 0) {
            out = pp_append(out, digits, (size_t)sci_exp + 1);
            *out++ = '.';
            out = pp_append(out, digits + sci_exp + 1, len - (size_t)sci_exp - 1);
        } else {
            out = pp_append(out, "0.", 2);
            out = pp_append_zeros(out, -sci_exp - 1);
            out = pp_append(out, digits, len);
        }
    } else {
        *out++ = digits[0];
        if (len > 1) {
            *out++ = '.';
            out = pp_append(out, digits + 1, len - 1);
        }
        out += snprintf(out, 8, "e%+d", (int)sci_exp);
    }
    *out = '\0';
    return (size_t)(out - text);
}

/* f16 */

#define PP_F16_SIGN 0x8000U
#define PP_F16_EXP_MASK 0x7C00U
#define PP_F16_NAN 0x7E00U
#define PP_F16_FRACTION_BITS 10
#define PP_F16_BIAS 15

static bool pp_f16_is_nan(uint16_t bits) {
    return (bits & ~PP_F16_SIGN) > PP_F16_EXP_MASK;
}

bool pp_f16_is_valid_bits(uint16_t bits) {
    return pp_f16_is_nan(bits) ? bits == PP_F16_NAN : bits != PP_F16_SIGN;
}

uint16_t pp_f16_canonical(pp_f16 value) {
    if (pp_f16_is_nan(value.bits)) {
        return PP_F16_NAN;
    }
    return value.bits == PP_F16_SIGN ? 0 : value.bits;
}

uint16_t pp_f16_order_key(pp_f16 value) {
    uint16_t bits = pp_f16_canonical(value);
    if ((bits & PP_F16_SIGN) != 0) {
        return (uint16_t)~bits;
    }
    return (uint16_t)(bits | PP_F16_SIGN);
}

/**
 * Gets the bits of the magnitude of `significand * 2^(exp - 52)`, rounded with ties to even.
 *
 * - The `significand` has its 53rd bit set.
 * - A subnormal float is a multiple of `2^-24`, and a normal one of `2^(exp - 10)`.
 */
static uint16_t pp_f16_round_magnitude(int exp, uint64_t significand) {
    if (exp > PP_F16_BIAS) {
        return PP_F16_EXP_MASK;
    }
    int min_exp = 1 - PP_F16_BIAS;
    int shift = exp >= min_exp ? 42 : 28 - exp;
    if (shift > 53) {
        return 0;
    }
    uint64_t quotient = significand >> shift;
    uint64_t rest = significand & ((UINT64_C(1) << shift) - 1);
    uint64_t half = UINT64_C(1) << (shift - 1);
    bool is_up = rest > half || (rest == half && (quotient & 1) != 0);
    uint64_t exp_bits = exp >= min_exp ? (uint64_t)(exp - min_exp) << PP_F16_FRACTION_BITS : 0;
    return (uint16_t)(exp_bits + quotient + (is_up ? 1 : 0));
}

pp_f16 pp_f16_from_f64(double value) {
    pp_f16 result = {PP_F16_NAN};
    if (value != value) {
        return result;
    }
    uint64_t bits = pp_f64_bits(value);
    int exp = (int)((bits >> 52) & 0x7FF);
    uint16_t magnitude = 0;
    if (exp == 0x7FF) {
        magnitude = PP_F16_EXP_MASK;
    } else if (exp != 0) {
        uint64_t significand = (bits & ((UINT64_C(1) << 52) - 1)) | (UINT64_C(1) << 52);
        magnitude = pp_f16_round_magnitude(exp - 1023, significand);
    }
    uint16_t sign = (uint16_t)((bits >> 63) << 15);
    result.bits = magnitude == 0 ? 0 : (uint16_t)(sign | magnitude);
    return result;
}

double pp_f16_to_f64(pp_f16 value) {
    unsigned exp = (value.bits & PP_F16_EXP_MASK) >> PP_F16_FRACTION_BITS;
    uint64_t fraction = value.bits & 0x3FFU;
    double magnitude;
    if (exp == 0x1F) {
        magnitude = pp_f64_from_bits(fraction == 0 ? 0x7FF0000000000000U : 0x7FF8000000000000U);
    } else if (exp == 0) {
        magnitude = (double)fraction * pp_f64_from_bits((uint64_t)(1023 - 24) << 52);
    } else {
        uint64_t exp_bits = (uint64_t)(exp + 1023 - PP_F16_BIAS) << 52;
        magnitude = pp_f64_from_bits(exp_bits | (fraction << (52 - PP_F16_FRACTION_BITS)));
    }
    return (value.bits & PP_F16_SIGN) != 0 ? -magnitude : magnitude;
}

/** Computes `10.0^exp` by repeated squaring. */
static double pp_pow10_f64(unsigned exp) {
    double result = 1.0;
    double base = 10.0;
    while (exp > 0) {
        if ((exp & 1U) != 0) {
            result *= base;
        }
        exp >>= 1;
        if (exp > 0) {
            base *= base;
        }
    }
    return result;
}

double pp_f16_to_shortest_f64(pp_f16 value) {
    double exact = pp_f16_to_f64(value);
    if ((value.bits & PP_F16_EXP_MASK) == PP_F16_EXP_MASK || exact == 0) {
        return exact;
    }
    uint16_t bits = pp_f16_canonical(value);
    int exp = (int)((bits & PP_F16_EXP_MASK) >> PP_F16_FRACTION_BITS);
    uint64_t frac = bits & 0x3FFU;
    uint64_t sig = exp == 0 ? frac : ((UINT64_C(1) << PP_F16_FRACTION_BITS) | frac);
    int bit_exp = exp == 0 ? -24 : (exp - PP_F16_BIAS - PP_F16_FRACTION_BITS);
    bool is_even = (sig & 1U) == 0;
    bool asymmetric = sig == (UINT64_C(1) << PP_F16_FRACTION_BITS) && bit_exp > -24;

    uint64_t r_val = asymmetric ? (sig << 2) : (sig << 1);
    uint64_t d_lo = 1;
    uint64_t d_hi = asymmetric ? 2 : 1;
    int common_exp = asymmetric ? (bit_exp - 2) : (bit_exp - 1);
    uint64_t s = 1;
    if (common_exp >= 0) {
        r_val <<= (unsigned)common_exp;
        d_lo <<= (unsigned)common_exp;
        d_hi <<= (unsigned)common_exp;
    } else {
        s <<= (unsigned)(-common_exp);
    }

    int k = 0;
    uint64_t hi = r_val + d_hi;
    while (hi > 10 * s || (is_even && hi == 10 * s)) {
        s *= 10;
        k++;
    }
    while (hi < s || (!is_even && hi == s)) {
        r_val *= 10;
        d_lo *= 10;
        d_hi *= 10;
        hi = r_val + d_hi;
        k--;
    }

    uint64_t digits = 0;
    for (;;) {
        uint64_t digit = r_val / s;
        r_val %= s;
        bool low_ok = is_even ? r_val <= d_lo : r_val < d_lo;
        bool high_ok = is_even ? r_val + d_hi >= s : r_val + d_hi > s;
        if (!low_ok && !high_ok) {
            digits = digits * 10 + digit;
            r_val *= 10;
            d_lo *= 10;
            d_hi *= 10;
            k--;
        } else if (low_ok && !high_ok) {
            digits = digits * 10 + digit;
            break;
        } else if (!low_ok) {
            digits = digits * 10 + digit + 1;
            break;
        } else {
            uint64_t two_r = r_val * 2;
            uint64_t chosen = digit;
            if (two_r > s) {
                chosen = digit + 1;
            } else if (two_r == s) {
                chosen = digit + (digit & 1U);
            }
            digits = digits * 10 + chosen;
            break;
        }
    }
    double mag = k >= 0 ? (double)digits * pp_pow10_f64((unsigned)k)
                        : (double)digits / pp_pow10_f64((unsigned)(-k));
    return (bits & PP_F16_SIGN) != 0 ? -mag : mag;
}

/* f128 */

#define PP_F128_SIGN 0x8000000000000000U
#define PP_F128_EXP_MASK 0x7FFF000000000000U
#define PP_F128_NAN 0x7FFF800000000000U
#define PP_F128_FRACTION_MASK 0x0000FFFFFFFFFFFFU
#define PP_F128_FRACTION_BITS 112
#define PP_F128_BIAS 16383

/** The exponent of the lowest bit of a subnormal float. (`2^-16494`) */
#define PP_F128_MIN_BIT_EXP (1 - PP_F128_BIAS - PP_F128_FRACTION_BITS)

/** The largest exponent of the first digit of a finite float. */
#define PP_F128_MAX_SCI_EXP 4932

/** The exponent of the first digit below which a float is 0. (half of `2^-16494` is `3e-4966`) */
#define PP_F128_MIN_SCI_EXP (-4967)

/** The most significant digits any float needs to be read back as itself. */
#define PP_F128_MAX_DIGITS 36

static bool pp_f128_is_nan(pp_u128 bits) {
    uint64_t high = bits.high & ~PP_F128_SIGN;
    return high > PP_F128_EXP_MASK || (high == PP_F128_EXP_MASK && bits.low != 0);
}

static bool pp_f128_is_finite(pp_u128 bits) {
    return (bits.high & PP_F128_EXP_MASK) != PP_F128_EXP_MASK;
}

bool pp_f128_is_valid_bits(pp_u128 bits) {
    if (pp_f128_is_nan(bits)) {
        return bits.high == PP_F128_NAN && bits.low == 0;
    }
    return bits.high != PP_F128_SIGN || bits.low != 0;
}

pp_u128 pp_f128_canonical(pp_f128 value) {
    pp_u128 bits = value.bits;
    if (pp_f128_is_nan(bits)) {
        bits.high = PP_F128_NAN;
        bits.low = 0;
    } else if (bits.high == PP_F128_SIGN && bits.low == 0) {
        bits.high = 0;
    }
    return bits;
}

pp_u128 pp_f128_order_key(pp_f128 value) {
    pp_u128 bits = pp_f128_canonical(value);
    if ((bits.high & PP_F128_SIGN) != 0) {
        bits.high = ~bits.high;
        bits.low = ~bits.low;
    } else {
        bits.high |= PP_F128_SIGN;
    }
    return bits;
}

/** Gets the float of the `bits`, as the one NaN when they are any NaN and `0.0` for `-0.0`. */
static pp_f128 pp_f128_normalized(pp_u128 bits) {
    pp_f128 value = {bits};
    value.bits = pp_f128_canonical(value);
    return value;
}

pp_f128 pp_f128_from_f64(double value) {
    uint64_t bits = pp_f64_bits(value);
    int exp = (int)((bits >> 52) & 0x7FF);
    uint64_t fraction = bits & ((UINT64_C(1) << 52) - 1);
    pp_u128 magnitude = {0, 0};
    if (exp == 0x7FF) {
        magnitude.high = PP_F128_EXP_MASK;
        magnitude.low = fraction;
    } else if (exp == 0 && fraction != 0) {
        unsigned top = pp_u128_bit_len(pp_u128_of(fraction)) - 1;
        magnitude = pp_u128_shl(pp_u128_of(fraction), PP_F128_FRACTION_BITS - top);
        magnitude.high &= PP_F128_FRACTION_MASK;
        magnitude.high |= (uint64_t)((int)top - 1074 + PP_F128_BIAS) << 48;
    } else if (exp != 0) {
        magnitude = pp_u128_shl(pp_u128_of(fraction), 60);
        magnitude.high |= (uint64_t)(exp - 1023 + PP_F128_BIAS) << 48;
    }
    magnitude.high |= bits & PP_F128_SIGN;
    return pp_f128_normalized(magnitude);
}

/**
 * Gets the integer significand of the finite float `bits`, and the exponent of its lowest bit.
 *
 * - The float is `significand * 2^bit_exp`, without its sign.
 */
static pp_u128 pp_f128_parts(pp_u128 bits, int *bit_exp) {
    int exp = (int)((bits.high >> 48) & 0x7FFF);
    pp_u128 significand = {bits.low, bits.high & PP_F128_FRACTION_MASK};
    *bit_exp = PP_F128_MIN_BIT_EXP;
    if (exp != 0) {
        significand.high |= UINT64_C(1) << 48;
        *bit_exp = exp - 1 + PP_F128_MIN_BIT_EXP;
    }
    return significand;
}

/**
 * Gets the bits of the `double` of `significand * 2^low_exp`.
 *
 * - The `significand` is less than `2^53`, or is `2^53` from rounding up.
 * - A normal `significand` has its 53rd bit, which adds 1 to the exponent bits.
 */
static uint64_t pp_f64_bits_of(int low_exp, uint64_t significand) {
    uint64_t exp_bits = (significand >> 52) != 0 ? (uint64_t)(low_exp + 1074) << 52 : 0;
    return exp_bits + significand;
}

/** Gets the bits of the `double` magnitude nearest to `significand * 2^bit_exp`. */
static uint64_t pp_f128_round_to_f64(pp_u128 significand, int bit_exp) {
    if (pp_u128_is_zero(significand)) {
        return 0;
    }
    int exp = (int)pp_u128_bit_len(significand) - 1 + bit_exp;
    if (exp > 1023) {
        return 0x7FF0000000000000U;
    }
    int low_exp = exp - 52 > -1074 ? exp - 52 : -1074;
    int shift = low_exp - bit_exp;
    if (shift <= 0) {
        return pp_f64_bits_of(low_exp, significand.low << -shift);
    }
    if (shift > 128) {
        return 0;
    }
    pp_u128 zero = {0, 0};
    pp_u128 quotient = shift == 128 ? zero : pp_u128_shr(significand, (unsigned)shift);
    pp_u128 rest = pp_u128_low_bits(significand, (unsigned)shift);
    pp_u128 half = pp_u128_shl(pp_u128_of(1), (unsigned)shift - 1);
    int order = pp_u128_compare(rest, half);
    bool is_up = order > 0 || (order == 0 && (quotient.low & 1) != 0);
    return pp_f64_bits_of(low_exp, quotient.low + (is_up ? 1 : 0));
}

double pp_f128_to_f64(pp_f128 value) {
    pp_u128 bits = pp_f128_canonical(value);
    if (pp_f128_is_nan(bits)) {
        return pp_f64_from_bits(0x7FF8000000000000U);
    }
    uint64_t magnitude = 0x7FF0000000000000U;
    if (pp_f128_is_finite(bits)) {
        int bit_exp;
        pp_u128 significand = pp_f128_parts(bits, &bit_exp);
        magnitude = pp_f128_round_to_f64(significand, bit_exp);
    }
    return pp_f64_from_bits((bits.high & PP_F128_SIGN) | magnitude);
}

/** Checks if the `quotient` with the remainder `rest` of a division by `den` rounds up. */
static bool pp_is_round_up(pp_big *rest, const pp_big *den, pp_u128 quotient) {
    pp_big_shl(rest, 1);
    int order = pp_big_compare(rest, den);
    return order > 0 || (order == 0 && (quotient.low & 1) != 0);
}

/** Gets the bits of the magnitude `significand * 2^bit_exp`, which is at most infinite. */
static pp_u128 pp_f128_magnitude_bits(pp_u128 significand, int64_t bit_exp) {
    int64_t exp = (significand.high >> 48) != 0 ? bit_exp - PP_F128_MIN_BIT_EXP : 0;
    pp_u128 bits = significand;
    bits.high += (uint64_t)exp << 48;
    pp_u128 infinity = {0, PP_F128_EXP_MASK};
    return pp_u128_compare(bits, infinity) > 0 ? infinity : bits;
}

/** Gets the bits of the magnitude nearest to the `decimal`, which is in the range of a float. */
static pp_error pp_f128_nearest_magnitude(const pp_decimal_number *decimal, pp_u128 *out) {
    uint32_t stack_limbs[5 * PP_BIG_LIMBS];
    uint32_t *heap_limbs = NULL;
    size_t cap = PP_BIG_LIMBS;
    uint32_t *pool = stack_limbs;
    if (decimal->len > 1000) {
        cap = PP_BIG_PARSE_LIMBS;
        heap_limbs = malloc(5 * cap * sizeof *heap_limbs);
        if (heap_limbs == NULL) {
            return PP_ERROR_OUT_OF_MEMORY;
        }
        pool = heap_limbs;
    }
    pp_big num = {pool, 0, cap};
    pp_big den = {pool + cap, 0, cap};
    pp_big rest = {pool + 2 * cap, 0, cap};
    pp_big divisor = {pool + 3 * cap, 0, cap};
    pp_big shifted = {pool + 4 * cap, 0, cap};
    pp_big_set_digits(&num, decimal->digits, decimal->len);
    pp_big_set_u128(&den, pp_u128_of(1));
    if (decimal->exp >= 0) {
        pp_big_mul_pow10(&num, (uint64_t)decimal->exp);
    } else {
        pp_big_mul_pow10(&den, (uint64_t)-decimal->exp);
    }
    int64_t bit_exp = (int64_t)pp_big_bit_len(&num) - (int64_t)pp_big_bit_len(&den);
    bit_exp -= PP_F128_FRACTION_BITS;
    for (;;) {
        bit_exp = bit_exp < PP_F128_MIN_BIT_EXP ? PP_F128_MIN_BIT_EXP : bit_exp;
        pp_big_copy(&rest, &num);
        pp_big_copy(&divisor, &den);
        if (bit_exp >= 0) {
            pp_big_shl(&divisor, (uint64_t)bit_exp);
        } else {
            pp_big_shl(&rest, (uint64_t)-bit_exp);
        }
        pp_u128 quotient = pp_big_div(&rest, &divisor, &shifted);
        if ((quotient.high >> 49) != 0) {
            bit_exp++;
        } else if ((quotient.high >> 48) == 0 && bit_exp > PP_F128_MIN_BIT_EXP) {
            bit_exp--;
        } else {
            if (pp_is_round_up(&rest, &divisor, quotient)) {
                quotient = pp_u128_add_small(quotient, 1);
            }
            *out = pp_f128_magnitude_bits(quotient, bit_exp);
            free(heap_limbs);
            return PP_OK;
        }
    }
}

/** Gets the bits of the float nearest to the `decimal`, with ties to even. */
static pp_error pp_f128_from_decimal(const pp_decimal_number *decimal, pp_u128 *out) {
    pp_u128 bits = {0, 0};
    if (decimal->len > 0 && pp_sci_exp(decimal) > PP_F128_MAX_SCI_EXP) {
        bits.high = PP_F128_EXP_MASK;
    } else if (decimal->len > 0 && pp_sci_exp(decimal) >= PP_F128_MIN_SCI_EXP) {
        pp_error error = pp_f128_nearest_magnitude(decimal, &bits);
        if (error != PP_OK) {
            return error;
        }
    }
    bits.high |= decimal->is_negative ? PP_F128_SIGN : 0;
    *out = pp_f128_normalized(bits).bits;
    return PP_OK;
}

/** Sets the `decimal` to the shortest one that is read back as the finite float `bits`. */
static void pp_f128_shortest(pp_u128 bits, pp_decimal_number *decimal) {
    int bit_exp;
    pp_u128 significand = pp_f128_parts(bits, &bit_exp);
    decimal->is_negative = (bits.high & PP_F128_SIGN) != 0;
    decimal->len = 0;
    decimal->exp = 0;
    if (pp_u128_is_zero(significand)) {
        decimal->is_negative = false;
        return;
    }
    bool is_even = (significand.low & 1U) == 0;
    pp_u128 power_boundary = {0, UINT64_C(1) << 48};
    bool asymmetric =
        pp_u128_compare(significand, power_boundary) == 0 && bit_exp > PP_F128_MIN_BIT_EXP;
    pp_u128 val_num = pp_u128_shl(significand, asymmetric ? 2 : 1);
    pp_u128 d_lo_num = pp_u128_of(1);
    pp_u128 d_hi_num = pp_u128_of(asymmetric ? 2 : 1);
    int common_exp = asymmetric ? bit_exp - 2 : bit_exp - 1;

    pp_u128 hi_num = pp_u128_add_small(val_num, d_hi_num.low);
    double top_hi = (double)((int)pp_u128_bit_len(hi_num) - 1 + common_exp);
    double scaled = top_hi * 0.30102999566398119521;
    int64_t k = (int64_t)scaled;
    k -= (double)k > scaled ? 1 : 0;

    uint32_t r_limbs[PP_BIG_LIMBS];
    uint32_t lo_limbs[PP_BIG_LIMBS];
    uint32_t hi_limbs[PP_BIG_LIMBS];
    uint32_t s_limbs[PP_BIG_LIMBS];
    uint32_t tmp_limbs[PP_BIG_LIMBS];
    uint32_t ten_limbs[PP_BIG_LIMBS];
    pp_big r_val = {r_limbs, 0, PP_BIG_LIMBS};
    pp_big d_lo = {lo_limbs, 0, PP_BIG_LIMBS};
    pp_big d_hi = {hi_limbs, 0, PP_BIG_LIMBS};
    pp_big s = {s_limbs, 0, PP_BIG_LIMBS};
    pp_big tmp = {tmp_limbs, 0, PP_BIG_LIMBS};
    pp_big ten_s = {ten_limbs, 0, PP_BIG_LIMBS};

    pp_big_set_u128(&r_val, val_num);
    pp_big_set_u128(&d_lo, d_lo_num);
    pp_big_set_u128(&d_hi, d_hi_num);
    pp_big_set_u128(&s, pp_u128_of(1));
    if (common_exp >= 0) {
        pp_big_shl(&r_val, (uint64_t)common_exp);
        pp_big_shl(&d_lo, (uint64_t)common_exp);
        pp_big_shl(&d_hi, (uint64_t)common_exp);
    } else {
        pp_big_shl(&s, (uint64_t)-common_exp);
    }
    if (k >= 0) {
        pp_big_mul_pow10(&s, (uint64_t)k);
    } else {
        uint64_t neg_k = (uint64_t)-k;
        pp_big_mul_pow10(&r_val, neg_k);
        pp_big_mul_pow10(&d_lo, neg_k);
        pp_big_mul_pow10(&d_hi, neg_k);
    }

    for (;;) {
        pp_big_copy(&tmp, &r_val);
        pp_big_add(&tmp, &d_hi);
        pp_big_copy(&ten_s, &s);
        pp_big_mul_add(&ten_s, 10, 0);
        int cmp_ten = pp_big_compare(&tmp, &ten_s);
        int cmp_s = pp_big_compare(&tmp, &s);
        if (cmp_ten > 0 || (is_even && cmp_ten == 0)) {
            pp_big_copy(&s, &ten_s);
            k++;
        } else if (cmp_s < 0 || (!is_even && cmp_s == 0)) {
            pp_big_mul_add(&r_val, 10, 0);
            pp_big_mul_add(&d_lo, 10, 0);
            pp_big_mul_add(&d_hi, 10, 0);
            k--;
        } else {
            break;
        }
    }

    size_t out_len = 0;
    for (;;) {
        uint8_t digit = (uint8_t)pp_big_div(&r_val, &s, &tmp).low;
        int cmp_lo = pp_big_compare(&r_val, &d_lo);
        bool low_ok = is_even ? cmp_lo <= 0 : cmp_lo < 0;
        pp_big_copy(&tmp, &r_val);
        pp_big_add(&tmp, &d_hi);
        int cmp_hi = pp_big_compare(&tmp, &s);
        bool high_ok = is_even ? cmp_hi >= 0 : cmp_hi > 0;
        if (!low_ok && !high_ok) {
            decimal->digits[out_len++] = (char)('0' + digit);
            pp_big_mul_add(&r_val, 10, 0);
            pp_big_mul_add(&d_lo, 10, 0);
            pp_big_mul_add(&d_hi, 10, 0);
            k--;
        } else if (low_ok && !high_ok) {
            decimal->digits[out_len++] = (char)('0' + digit);
            break;
        } else if (!low_ok) {
            decimal->digits[out_len++] = (char)('0' + digit + 1);
            break;
        } else {
            pp_big_shl(&r_val, 1);
            int cmp_half = pp_big_compare(&r_val, &s);
            uint8_t chosen = digit;
            if (cmp_half > 0) {
                chosen = (uint8_t)(digit + 1);
            } else if (cmp_half == 0) {
                chosen = (uint8_t)(digit + (digit & 1U));
            }
            decimal->digits[out_len++] = (char)('0' + chosen);
            break;
        }
    }
    while (out_len > 0 && decimal->digits[out_len - 1] == '0') {
        out_len--;
        k++;
    }
    decimal->len = out_len;
    decimal->exp = k;
}

/** Writes the `name` and a 0 byte to the `text`, and gets the length of the `name`. */
static size_t pp_put_name(const char *name, char *text) {
    size_t len = strlen(name);
    memcpy(text, name, len + 1);
    return len;
}

size_t pp_f128_to_text(pp_f128 value, char text[PP_NUMBER_TEXT_SIZE]) {
    pp_u128 bits = pp_f128_canonical(value);
    if (pp_f128_is_nan(bits)) {
        return pp_put_name("NaN", text);
    }
    if (!pp_f128_is_finite(bits)) {
        return pp_put_name((bits.high & PP_F128_SIGN) != 0 ? "-Infinity" : "Infinity", text);
    }
    char digits[PP_F128_MAX_DIGITS + 4];
    pp_decimal_number decimal = {false, digits, 0, 0};
    pp_f128_shortest(bits, &decimal);
    return pp_decimal_text(&decimal, text);
}

/** Checks if the `len` `text` is the `name`. */
static bool pp_is_text(const char *text, size_t len, const char *name) {
    return len == strlen(name) && memcmp(text, name, len) == 0;
}

pp_error pp_f128_from_text(const char *text, size_t len, pp_f128 *value) {
    if (value == NULL || (text == NULL && len > 0)) {
        return PP_ERROR_NULL;
    }
    pp_u128 bits = {0, PP_F128_NAN};
    if (pp_is_text(text, len, "Infinity") || pp_is_text(text, len, "-Infinity")) {
        bits.high = PP_F128_EXP_MASK | (text[0] == '-' ? PP_F128_SIGN : 0);
    } else if (!pp_is_text(text, len, "NaN")) {
        char digits[PP_DECIMAL_DIGITS + 1];
        pp_decimal_number decimal = {false, digits, 0, 0};
        if (!pp_decimal_parse(text, len, &decimal)) {
            return PP_ERROR_INVALID_FLOAT;
        }
        pp_error error = pp_f128_from_decimal(&decimal, &bits);
        if (error != PP_OK) {
            return error;
        }
    }
    value->bits = bits;
    return PP_OK;
}

/* Fixed-Point Decimals */

/** Gets the magnitude and the sign of the `fixed<P, S>` of the `type` at the `value`. */
static pp_u128 pp_fixed_magnitude(const pp_type *type, const void *value, bool *is_negative) {
    pp_u128 magnitude = {0, 0};
    if (type->kind == PP_KIND_FIXED64) {
        pp_fixed64 fixed;
        memcpy(&fixed, value, sizeof fixed);
        *is_negative = fixed.scaled < 0;
        magnitude.low = *is_negative ? 0 - (uint64_t)fixed.scaled : (uint64_t)fixed.scaled;
    } else {
        pp_fixed128 fixed;
        memcpy(&fixed, value, sizeof fixed);
        *is_negative = fixed.scaled.high < 0;
        magnitude.low = fixed.scaled.low;
        magnitude.high = (uint64_t)fixed.scaled.high;
        magnitude = *is_negative ? pp_u128_negate(magnitude) : magnitude;
    }
    return magnitude;
}

bool pp_fixed_is_valid(const pp_type *type, const void *value) {
    if (type == NULL || value == NULL) {
        return false;
    }
    bool is_negative;
    pp_u128 magnitude = pp_fixed_magnitude(type, value, &is_negative);
    return pp_u128_compare(magnitude, pp_pow10(PP_INFO(pp_fixed_info, type)->precision)) < 0;
}

size_t pp_fixed_to_text(const pp_type *type, const void *value, char text[PP_NUMBER_TEXT_SIZE]) {
    size_t scale = PP_INFO(pp_fixed_info, type)->scale;
    bool is_negative;
    pp_u128 magnitude = pp_fixed_magnitude(type, value, &is_negative);
    char digits[PP_TEXT_SIZE];
    size_t len = pp_u128_text(magnitude, digits);
    char padded[PP_TEXT_SIZE];
    size_t zeros = len < scale + 1 ? scale + 1 - len : 0;
    memset(padded, '0', zeros);
    memcpy(padded + zeros, digits, len);
    len += zeros;
    char *out = text;
    if (is_negative) {
        *out++ = '-';
    }
    out = pp_append(out, padded, len - scale);
    if (scale > 0) {
        *out++ = '.';
        out = pp_append(out, padded + len - scale, scale);
    }
    *out = '\0';
    return (size_t)(out - text);
}

double pp_fixed_to_f64(const pp_type *type, const void *value) {
    char text[PP_NUMBER_TEXT_SIZE];
    size_t len = pp_fixed_to_text(type, value, text);
    double result = 0;
    (void)pp_parse_double(text, len, &result);
    return result;
}

/** Adds the decimal `digits` to the `scaled` integer, and checks that it fits. */
static bool pp_fixed_add_digits(pp_u128 *scaled, const char *digits, size_t len) {
    bool fits = true;
    for (size_t i = 0; i < len; i++) {
        fits = pp_u128_mul_add(scaled, 10, (uint32_t)(digits[i] - '0')) && fits;
    }
    return fits;
}

pp_error pp_fixed_from_text(const pp_type *type, const char *text, size_t len, void *value) {
    if (type == NULL || value == NULL || (text == NULL && len > 0)) {
        return PP_ERROR_NULL;
    }
    const pp_fixed_info *info = PP_INFO(pp_fixed_info, type);
    bool is_negative = len > 0 && text[0] == '-';
    size_t i = is_negative ? 1 : 0;
    size_t integer = i;
    while (i < len && pp_is_digit(text[i])) {
        i++;
    }
    size_t integer_len = i - integer;
    size_t fraction = i;
    size_t fraction_len = 0;
    if (i < len && text[i] == '.') {
        fraction = ++i;
        while (i < len && pp_is_digit(text[i])) {
            i++;
        }
        fraction_len = i - fraction;
        if (fraction_len == 0) {
            return PP_ERROR_INVALID_FIXED;
        }
    }
    if (integer_len == 0 || i != len || fraction_len > info->scale) {
        return PP_ERROR_INVALID_FIXED;
    }
    pp_u128 scaled = {0, 0};
    bool fits = pp_fixed_add_digits(&scaled, text + integer, integer_len);
    fits = pp_fixed_add_digits(&scaled, text + fraction, fraction_len) && fits;
    for (size_t k = fraction_len; k < info->scale; k++) {
        fits = pp_u128_mul_add(&scaled, 10, 0) && fits;
    }
    if (!fits || pp_u128_compare(scaled, pp_pow10(info->precision)) >= 0) {
        return PP_ERROR_INVALID_FIXED;
    }
    scaled = is_negative ? pp_u128_negate(scaled) : scaled;
    if (type->kind == PP_KIND_FIXED64) {
        pp_fixed64 fixed = {(int64_t)scaled.low};
        memcpy(value, &fixed, sizeof fixed);
    } else {
        pp_fixed128 fixed = {{scaled.low, (int64_t)scaled.high}};
        memcpy(value, &fixed, sizeof fixed);
    }
    return PP_OK;
}

/* Probabilities */

/** Gets the bits of the probability nearest to the `value`, of which `max` is 1. */
static uint64_t pp_probability_bits(double value, uint64_t max) {
    if (value != value || value <= 0) {
        return 0;
    }
    if (value >= 1) {
        return max;
    }
    double scaled = value * (double)max;
    uint64_t bits = (uint64_t)scaled;
    return scaled - (double)bits >= 0.5 ? bits + 1 : bits;
}

pp_p8 pp_p8_from_f64(double value) {
    pp_p8 probability = {(uint8_t)pp_probability_bits(value, UINT8_MAX)};
    return probability;
}

double pp_p8_to_f64(pp_p8 value) {
    return (double)value.bits / (double)UINT8_MAX;
}

pp_p16 pp_p16_from_f64(double value) {
    pp_p16 probability = {(uint16_t)pp_probability_bits(value, UINT16_MAX)};
    return probability;
}

double pp_p16_to_f64(pp_p16 value) {
    return (double)value.bits / (double)UINT16_MAX;
}

pp_p32 pp_p32_from_f64(double value) {
    pp_p32 probability = {(uint32_t)pp_probability_bits(value, UINT32_MAX)};
    return probability;
}

double pp_p32_to_f64(pp_p32 value) {
    return (double)value.bits / (double)UINT32_MAX;
}

/* Big Integers */

/** Checks if the last byte of the `len` bytes only holds the sign, which the byte before has. */
static bool pp_is_extra_sign(const uint8_t *bytes, size_t len) {
    uint8_t last = bytes[len - 1];
    uint8_t before = bytes[len - 2];
    return (last == 0x00 && (before & 0x80) == 0) || (last == 0xFF && (before & 0x80) != 0);
}

bool pp_bigint_is_valid(pp_bigint value) {
    if (value.len == 0) {
        return true;
    }
    if (value.data == NULL) {
        return false;
    }
    if (value.len == 1) {
        return value.data[0] != 0;
    }
    return !pp_is_extra_sign(value.data, value.len);
}

pp_bigint pp_bigint_from_signed_bytes(const uint8_t *bytes, size_t len) {
    pp_bigint value = {bytes, bytes == NULL ? 0 : len};
    while (value.len >= 2 && pp_is_extra_sign(bytes, value.len)) {
        value.len--;
    }
    if (value.len == 1 && bytes[0] == 0) {
        value.len = 0;
    }
    return value;
}

pp_bigint pp_bigint_from_i64(int64_t value, uint8_t bytes[PP_BIGINT_INT_SIZE]) {
    pp_i128 wide = {(uint64_t)value, value < 0 ? -1 : 0};
    return pp_bigint_from_i128(wide, bytes);
}

pp_bigint pp_bigint_from_u64(uint64_t value, uint8_t bytes[PP_BIGINT_INT_SIZE]) {
    return pp_bigint_from_u128(pp_u128_of(value), bytes);
}

pp_bigint pp_bigint_from_i128(pp_i128 value, uint8_t bytes[PP_BIGINT_INT_SIZE]) {
    pp_put_u64(bytes, value.low);
    pp_put_u64(bytes + 8, (uint64_t)value.high);
    return pp_bigint_from_signed_bytes(bytes, 16);
}

pp_bigint pp_bigint_from_u128(pp_u128 value, uint8_t bytes[PP_BIGINT_INT_SIZE]) {
    pp_put_u64(bytes, value.low);
    pp_put_u64(bytes + 8, value.high);
    bytes[16] = 0;
    return pp_bigint_from_signed_bytes(bytes, PP_BIGINT_INT_SIZE);
}

static bool pp_bigint_is_negative(pp_bigint value) {
    return value.len > 0 && (value.data[value.len - 1] & 0x80) != 0;
}

bool pp_bigint_to_i128(pp_bigint value, pp_i128 *out) {
    if (out == NULL || value.len > 16) {
        return false;
    }
    uint8_t bytes[16];
    memset(bytes, pp_bigint_is_negative(value) ? 0xFF : 0, sizeof bytes);
    if (value.len > 0) {
        memcpy(bytes, value.data, value.len);
    }
    out->low = pp_read_u64(bytes);
    out->high = (int64_t)pp_read_u64(bytes + 8);
    return true;
}

bool pp_bigint_to_u128(pp_bigint value, pp_u128 *out) {
    size_t len = value.len > 0 && value.data[value.len - 1] == 0 ? value.len - 1 : value.len;
    if (out == NULL || pp_bigint_is_negative(value) || len > 16) {
        return false;
    }
    uint8_t bytes[16] = {0};
    if (len > 0) {
        memcpy(bytes, value.data, len);
    }
    out->low = pp_read_u64(bytes);
    out->high = pp_read_u64(bytes + 8);
    return true;
}

bool pp_bigint_to_i64(pp_bigint value, int64_t *out) {
    pp_i128 wide;
    if (out == NULL || !pp_bigint_to_i128(value, &wide)) {
        return false;
    }
    int64_t low = (int64_t)wide.low;
    if (wide.high != (low < 0 ? -1 : 0)) {
        return false;
    }
    *out = low;
    return true;
}

bool pp_bigint_to_u64(pp_bigint value, uint64_t *out) {
    pp_u128 wide;
    if (out == NULL || !pp_bigint_to_u128(value, &wide) || wide.high != 0) {
        return false;
    }
    *out = wide.low;
    return true;
}

int pp_bigint_compare(pp_bigint a, pp_bigint b) {
    bool is_negative = pp_bigint_is_negative(a);
    if (is_negative != pp_bigint_is_negative(b)) {
        return is_negative ? -1 : 1;
    }
    if (a.len != b.len) {
        return (a.len < b.len) != is_negative ? -1 : 1;
    }
    for (size_t i = a.len; i > 0; i--) {
        if (a.data[i - 1] != b.data[i - 1]) {
            return a.data[i - 1] < b.data[i - 1] ? -1 : 1;
        }
    }
    return 0;
}

/** Sets the integer to the magnitude of the valid `value`. */
static void pp_big_set_magnitude(pp_big *big, pp_bigint value) {
    bool is_negative = pp_bigint_is_negative(value);
    unsigned carry = is_negative ? 1 : 0;
    unsigned fill = is_negative ? 0xFFU : 0;
    big->len = 0;
    for (size_t i = 0; i < value.len; i += 4) {
        uint32_t limb = 0;
        for (size_t j = 0; j < 4; j++) {
            unsigned byte = i + j < value.len ? (unsigned)value.data[i + j] : fill;
            if (is_negative) {
                byte = (~byte & 0xFFU) + carry;
                carry = byte >> 8;
            }
            limb |= (uint32_t)(byte & 0xFFU) << (8 * j);
        }
        pp_big_push(big, limb);
    }
    pp_big_trim(big);
}

char *pp_bigint_text_malloc(pp_bigint value, size_t *len) {
    if (value.len > (SIZE_MAX - 3) / 3) {
        return NULL;
    }
    size_t capacity = value.len * 3 + 2;
    char *text = malloc(capacity + 1);
    uint32_t *limbs = malloc((value.len / 4 + 1) * sizeof *limbs);
    if (text == NULL || limbs == NULL) {
        free(text);
        free(limbs);
        return NULL;
    }
    pp_big big = {limbs, 0, value.len / 4 + 1};
    pp_big_set_magnitude(&big, value);
    char *end = text + capacity;
    char *out = end;
    while (big.len > 0) {
        uint32_t part = pp_big_div_small(&big, 1000000000);
        for (int i = 0; i < 9 && (big.len > 0 || part != 0); i++) {
            *--out = (char)('0' + part % 10);
            part /= 10;
        }
    }
    if (out == end) {
        *--out = '0';
    }
    if (pp_bigint_is_negative(value)) {
        *--out = '-';
    }
    *len = (size_t)(end - out);
    memmove(text, out, *len);
    text[*len] = '\0';
    free(limbs);
    return text;
}

pp_error pp_bigint_to_text(pp_bigint value, pp_arena *arena, pp_string *text) {
    if (arena == NULL || text == NULL || (value.data == NULL && value.len > 0)) {
        return PP_ERROR_NULL;
    }
    size_t len;
    char *digits = pp_bigint_text_malloc(value, &len);
    char *copy = digits == NULL ? NULL : pp_arena_alloc(arena, len + 1, 1);
    if (copy != NULL) {
        memcpy(copy, digits, len + 1);
    }
    free(digits);
    text->data = copy;
    text->len = copy == NULL ? 0 : len;
    return copy == NULL ? PP_ERROR_OUT_OF_MEMORY : PP_OK;
}

pp_error pp_bigint_from_text(const char *text, size_t len, pp_arena *arena, pp_bigint *value) {
    if (arena == NULL || value == NULL || (text == NULL && len > 0)) {
        return PP_ERROR_NULL;
    }
    size_t start = len > 0 && text[0] == '-' ? 1 : 0;
    bool is_digits = start < len;
    for (size_t i = start; i < len; i++) {
        is_digits = is_digits && pp_is_digit(text[i]);
    }
    if (!is_digits) {
        return PP_ERROR_INVALID_BIG_INT;
    }
    size_t sig = start;
    while (sig < len && text[sig] == '0') {
        sig++;
    }
    if (sig == len) {
        *value = (pp_bigint){NULL, 0};
        return PP_OK;
    }
    size_t digits_len = len - sig;
    size_t limbs = digits_len / 9 + 2;
    if (limbs > (SIZE_MAX - 1) / sizeof(uint32_t)) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    uint32_t *memory = pp_arena_alloc(arena, limbs * sizeof *memory, _Alignof(uint32_t));
    uint8_t *bytes = pp_arena_alloc(arena, limbs * sizeof *memory + 1, 1);
    if (memory == NULL || bytes == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    pp_big big = {memory, 0, limbs};
    pp_big_set_digits(&big, text + sig, digits_len);
    size_t n = big.len * sizeof *memory + 1;
    unsigned carry = start == 1 ? 1 : 0;
    for (size_t i = 0; i < n; i++) {
        unsigned byte = i / 4 < big.len ? (big.limbs[i / 4] >> (8 * (i % 4))) & 0xFFU : 0;
        if (start == 1) {
            byte = (~byte & 0xFFU) + carry;
            carry = byte >> 8;
        }
        bytes[i] = (uint8_t)byte;
    }
    *value = pp_bigint_from_signed_bytes(bytes, n);
    return PP_OK;
}
