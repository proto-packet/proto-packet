/**
 * The text forms of the values in JSON, which match the Rust runtime's.
 */

#ifndef PP_JSON_H
#define PP_JSON_H

#include "pp_internal.h"

/** The most bytes of the text of a number, a date, a time of day or a UUID, with its 0 byte. */
#define PP_TEXT_SIZE 48

/**
 * Writes the shortest text that reads back as the finite `value`, as Rust's `zmij` does.
 *
 * - The `value` is a `float` when `is_f32`.
 * - Gets the length of the text.
 */
size_t pp_float_text(double value, bool is_f32, char *text);

/** Writes the decimal text of the `value`, and gets its length. */
size_t pp_u64_text(uint64_t value, char *text);

/** Writes the decimal text of the `value`, and gets its length. */
size_t pp_i64_text(int64_t value, char *text);

/** Writes the decimal text of the `value`, and gets its length. */
size_t pp_u128_text(pp_u128 value, char *text);

/** Writes the decimal text of the `value`, and gets its length. */
size_t pp_i128_text(pp_i128 value, char *text);

/** Parses the decimal `text` as Rust's `u64::from_str` does: a `+` and leading zeros are fine. */
bool pp_parse_u64(const char *text, size_t len, uint64_t *value);

/** Parses the decimal `text` as Rust's `i64::from_str` does. */
bool pp_parse_i64(const char *text, size_t len, int64_t *value);

/** Parses the decimal `text` as Rust's `u128::from_str` does. */
bool pp_parse_u128(const char *text, size_t len, pp_u128 *value);

/** Parses the decimal `text` as Rust's `i128::from_str` does. */
bool pp_parse_i128(const char *text, size_t len, pp_i128 *value);

/** Gets the length of the base-64 text of `len` bytes. */
size_t pp_base64_len(size_t len);

/** Writes the base-64 text of the `bytes`, with `=` padding. */
void pp_base64_encode(const uint8_t *bytes, size_t len, char *text);

/**
 * Decodes the base-64 `text` to the `bytes`, which have room for 3 bytes per 4 characters.
 *
 * Fails unless the `text` is padded, and the unused bits are zeros.
 */
bool pp_base64_decode(const char *text, size_t len, uint8_t *bytes, size_t *bytes_len);

/** Writes the ISO 8601 calendar date of the `date`, and gets its length. */
size_t pp_date_text(pp_date date, char *text);

/** Parses an ISO 8601 calendar date. (ex: `2024-02-29` or `+12345-01-01`) */
bool pp_parse_date(const char *text, size_t len, pp_date *date);

/** Writes the `HH:MM:SS` text of the `time`, with the fraction when it isn't 0. */
size_t pp_time_of_day_text(pp_timeofday time, char *text);

/** Parses the `HH:MM:SS` text of a time of day, with a fraction of 1 to 9 digits. */
bool pp_parse_time_of_day(const char *text, size_t len, pp_timeofday *time);

/** Writes the hyphenated lowercase text of the `uuid`, and gets its length. */
size_t pp_uuid_text(const pp_uuid *uuid, char *text);

/** Parses a UUID as Rust's `uuid` crate does: simple, hyphenated, braced or a URN. */
bool pp_parse_uuid(const char *text, size_t len, pp_uuid *uuid);

/**
 * Parses the `text` of a JSON number to the closest `value`.
 *
 * Fails when the number is too large for a `double`.
 */
pp_error pp_parse_double(const char *text, size_t len, double *value);

#endif
