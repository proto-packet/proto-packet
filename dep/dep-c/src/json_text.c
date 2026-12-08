#include "pp_json.h"

#include <float.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>

/* Floats */

/** A decimal number: `0.digits` times 10 to the `exponent`. */
typedef struct pp_decimal {
    char digits[24];
    size_t len;
    int exponent;
} pp_decimal;

/** Gets the `precision` digits closest to the positive `value`, with ties to even. */
static void pp_decimal_round(double value, int precision, pp_decimal *decimal) {
    char text[48];
    (void)snprintf(text, sizeof text, "%.*e", precision - 1, value);
    decimal->len = 0;
    const char *c = text;
    for (; *c != 'e'; c++) {
        if (*c >= '0' && *c <= '9') {
            decimal->digits[decimal->len++] = *c;
        }
    }
    decimal->digits[decimal->len] = '\0';
    decimal->exponent = (int)strtol(c + 1, NULL, 10) + 1;
}

/** Moves the `decimal` to the next one of the same length, up or down when `is_down`. */
static void pp_decimal_step(pp_decimal *decimal, bool is_down) {
    char *digits = decimal->digits;
    char edge = is_down ? '0' : '9';
    size_t i = decimal->len;
    while (i > 0 && digits[i - 1] == edge) {
        digits[i - 1] = is_down ? '9' : '0';
        i--;
    }
    if (i == 0) {
        digits[0] = '1';
        decimal->exponent++;
        return;
    }
    digits[i - 1] = (char)(digits[i - 1] + (is_down ? -1 : 1));
    if (digits[0] == '0') {
        memset(digits, '9', decimal->len);
        decimal->exponent--;
    }
}

/** Checks if the `decimal` reads back as the `value`, as a `float` when `is_f32`. */
static bool pp_decimal_reads_back(const pp_decimal *decimal, double value, bool is_f32) {
    char text[48];
    int exponent = decimal->exponent - (int)decimal->len;
    (void)snprintf(text, sizeof text, "%se%d", decimal->digits, exponent);
    if (is_f32) {
        return strtof(text, NULL) == (float)value;
    }
    return strtod(text, NULL) == value;
}

/**
 * Finds a decimal of the `precision` that reads back as the positive `value`.
 *
 * - The closest one is taken first, & then the next ones up & down.
 * - The next ones matter when the `value` is a power of 2, as the gap below it is smaller.
 */
static bool pp_decimal_find(double value, bool is_f32, int precision, pp_decimal *decimal) {
    pp_decimal_round(value, precision, decimal);
    if (pp_decimal_reads_back(decimal, value, is_f32)) {
        return true;
    }
    for (int is_down = 0; is_down <= 1; is_down++) {
        pp_decimal near = *decimal;
        pp_decimal_step(&near, is_down != 0);
        if (pp_decimal_reads_back(&near, value, is_f32)) {
            *decimal = near;
            return true;
        }
    }
    return false;
}

/**
 * Gets the shortest decimal that reads back as the positive finite `value`.
 *
 * - A decimal of `DBL_DIG` digits, or `FLT_DIG` for an `f32`, reads back as itself when normal.
 * - So when the closest one of those reads back, it has the shortest one, with trailing zeros.
 * - A decimal of a precision that reads back makes every longer precision read back.
 * - So the shortest of the longer precisions is found by a binary search.
 */
static void pp_shortest_decimal(double value, bool is_f32, pp_decimal *decimal) {
    int low = 1;
    int high = is_f32 ? 9 : 17;
    int digits = is_f32 ? FLT_DIG : DBL_DIG;
    bool is_found = false;
    if (value >= (is_f32 ? (double)FLT_MIN : DBL_MIN)) {
        pp_decimal_round(value, digits, decimal);
        is_found = pp_decimal_reads_back(decimal, value, is_f32);
        low = is_found ? digits : digits + 1;
        high = is_found ? digits : high;
    }
    if (!is_found) {
        pp_decimal_find(value, is_f32, high, decimal);
    }
    while (low < high) {
        int middle = low + (high - low) / 2;
        pp_decimal found;
        if (pp_decimal_find(value, is_f32, middle, &found)) {
            high = middle;
            *decimal = found;
        } else {
            low = middle + 1;
        }
    }
    while (decimal->len > 1 && decimal->digits[decimal->len - 1] == '0') {
        decimal->digits[--decimal->len] = '\0';
    }
}

/** Appends the `len` bytes of the `text` at the `out`, & gets the end. */
static char *pp_append(char *out, const char *text, size_t len) {
    memcpy(out, text, len);
    return out + len;
}

/** Appends the `count` zeros at the `out`, & gets the end. */
static char *pp_append_zeros(char *out, int count) {
    for (int i = 0; i < count; i++) {
        *out++ = '0';
    }
    return out;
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
    pp_shortest_decimal(value, is_f32, &decimal);
    const char *digits = decimal.digits;
    int len = (int)decimal.len;
    int kk = decimal.exponent;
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
        out += snprintf(out, 8, "e%+d", kk - 1);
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

/** Divides the 128-bit number of the `high` & the `low` halves by 10, & gets the remainder. */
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
 * Parses the decimal digits of the `len` `text` with an optional sign, as Rust's `parse` does.
 *
 * - A `+` is allowed, & a `-` only when `is_signed`.
 * - The magnitude is the 128 bits of the `high` & the `low` halves, & is false when it overflows.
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
    if (len > 0 && (text[0] == '+' || (is_signed && text[0] == '-'))) {
        *is_negative = text[0] == '-';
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

/** The alphabet of base 64, with `+` & `/`. */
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

/** Gets the year, the month & the day of the `days` since 1970-01-01. */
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

/** Gets the days since 1970-01-01 of the `year`, the `month` & the `day`. */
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

pp_error pp_parse_double(const char *text, size_t len, double *value) {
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
    (void)snprintf(copy + at, 32, "e%lld", exponent);
    *value = strtod(copy, NULL);
    if (copy != buffer) {
        free(copy);
    }
    return isinf(*value) ? PP_ERROR_JSON_VALUE : PP_OK;
}
