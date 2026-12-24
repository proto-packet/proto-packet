/**
 * The text forms of values: UTF-8, base-64, uuids, dates and times of day, and the order of strings.
 *
 * @module
 */

import { invalid, invalidValue } from './error.ts';

/** The decoder of UTF-8, which fails on invalid bytes and keeps a leading byte order mark. */
const UTF8_DECODER: TextDecoder = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });

/** The encoder of UTF-8. */
const UTF8_ENCODER: TextEncoder = new TextEncoder();

/** The base-64 characters of the 6-bit values. */
const BASE64: string = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';

/** The 6-bit values of the base-64 characters, by character code, or -1 for another character. */
const BASE64_VALUES: Int8Array = new Int8Array(128).fill(-1);
for (let index: number = 0; index < 64; index++) {
  BASE64_VALUES[BASE64.charCodeAt(index)] = index;
}

/** The two hex digits of each byte. */
const HEX: string[] = Array.from({ length: 256 }, (_: unknown, byte: number): string =>
  byte.toString(16).padStart(2, '0'),
);

/** The nanoseconds in a day. */
export const DAY_NANOS: number = 86_400_000_000_000;

/** Encodes the well-formed `text` to UTF-8. */
export function encodeUtf8(text: string): Uint8Array {
  return UTF8_ENCODER.encode(text);
}

/**
 * Decodes the UTF-8 `bytes` from the `start` to the `end`.
 *
 * - Fails with `InvalidUtf8` when the bytes aren't well-formed UTF-8.
 */
export function decodeUtf8(bytes: Uint8Array, start: number, end: number): string {
  if (end - start <= 16) {
    let text: string = '';
    for (let index: number = start; index < end; index++) {
      const byte: number = bytes[index]!;
      if (byte >= 0x80) {
        return decodeUtf8Slow(bytes, start, end);
      }
      text += String.fromCharCode(byte);
    }
    return text;
  }
  return decodeUtf8Slow(bytes, start, end);
}

/**
 * Checks the `bytes` from the `start` to the `end` are well-formed UTF-8, like {@link decodeUtf8}.
 *
 * - ASCII is checked without decoding it.
 */
export function checkUtf8(bytes: Uint8Array, start: number, end: number): void {
  for (let index: number = start; index < end; index++) {
    if (bytes[index]! >= 0x80) {
      decodeUtf8Slow(bytes, index, end);
      return;
    }
  }
}

/** Decodes the UTF-8 `bytes` from the `start` to the `end` with the decoder. */
function decodeUtf8Slow(bytes: Uint8Array, start: number, end: number): string {
  try {
    return UTF8_DECODER.decode(bytes.subarray(start, end));
  } catch {
    throw invalid('InvalidUtf8');
  }
}

/** Encodes the `bytes` as base-64 text, with its `=` padding. */
export function encodeBase64(bytes: Uint8Array): string {
  let text: string = '';
  let index: number = 0;
  for (; index + 3 <= bytes.length; index += 3) {
    const n: number = (bytes[index]! << 16) | (bytes[index + 1]! << 8) | bytes[index + 2]!;
    text += BASE64[n >> 18]! + BASE64[(n >> 12) & 63]! + BASE64[(n >> 6) & 63]! + BASE64[n & 63]!;
  }
  if (index + 1 === bytes.length) {
    const n: number = bytes[index]! << 16;
    text += BASE64[n >> 18]! + BASE64[(n >> 12) & 63]! + '==';
  } else if (index + 2 === bytes.length) {
    const n: number = (bytes[index]! << 16) | (bytes[index + 1]! << 8);
    text += BASE64[n >> 18]! + BASE64[(n >> 12) & 63]! + BASE64[(n >> 6) & 63]! + '=';
  }
  return text;
}

/** Gets the decoded byte length of padded base-64 `text` without decoding it, or `undefined` if invalid. */
export function base64DecodedLength(text: string): number | undefined {
  if (text.length % 4 !== 0) {
    return undefined;
  }
  let padding: number = 0;
  if (text.endsWith('==')) {
    padding = 2;
  } else if (text.endsWith('=')) {
    padding = 1;
  }
  return (text.length / 4) * 3 - padding;
}

/**
 * Decodes the base-64 `text`, which has its `=` padding.
 *
 * - The bits after the last byte must be 0, so every byte string has one text.
 * - Returns `undefined` when the `text` is invalid.
 */
export function decodeBase64(text: string): Uint8Array | undefined {
  if (text.length % 4 !== 0) {
    return undefined;
  }
  let padding: number = 0;
  if (text.endsWith('==')) {
    padding = 2;
  } else if (text.endsWith('=')) {
    padding = 1;
  }
  const bytes: Uint8Array = new Uint8Array((text.length / 4) * 3 - padding);
  let offset: number = 0;
  for (let index: number = 0; index < text.length; index += 4) {
    const isLast: boolean = index + 4 === text.length;
    const count: number = isLast ? 4 - padding : 4;
    let n: number = 0;
    for (let digit: number = 0; digit < 4; digit++) {
      let value: number = 0;
      if (digit < count) {
        const code: number = text.charCodeAt(index + digit);
        value = code < 128 ? BASE64_VALUES[code]! : -1;
        if (value < 0) {
          return undefined;
        }
      }
      n = (n << 6) | value;
    }
    const len: number = count - 1;
    if ((len < 3 && (n & 0xff) !== 0) || (len < 2 && (n & 0xff00) !== 0)) {
      return undefined;
    }
    bytes[offset++] = n >> 16;
    if (len > 1) {
      bytes[offset++] = (n >> 8) & 0xff;
    }
    if (len > 2) {
      bytes[offset++] = n & 0xff;
    }
  }
  return bytes;
}

/** Gets the lowercase hyphenated text of the 16 `bytes` of a uuid at the `offset`. */
export function uuidText(bytes: Uint8Array, offset: number): string {
  let text: string = '';
  for (let index: number = 0; index < 16; index++) {
    if (index === 4 || index === 6 || index === 8 || index === 10) {
      text += '-';
    }
    text += HEX[bytes[offset + index]!]!;
  }
  return text;
}

/**
 * Writes the 16 bytes of the lowercase hyphenated uuid `text` to the `bytes` at the `offset`.
 *
 * - Fails with `InvalidValue` when the `text` isn't a lowercase hyphenated uuid.
 */
export function writeUuid(text: unknown, bytes: Uint8Array, offset: number): void {
  if (typeof text !== 'string' || text.length !== 36) {
    throw invalidValue('a uuid as lowercase hyphenated text');
  }
  let position: number = 0;
  for (let index: number = 0; index < 16; index++) {
    if (index === 4 || index === 6 || index === 8 || index === 10) {
      if (text.charCodeAt(position++) !== 45) {
        throw invalidValue('a uuid as lowercase hyphenated text');
      }
    }
    const high: number = lowerHexValue(text.charCodeAt(position++));
    const low: number = lowerHexValue(text.charCodeAt(position++));
    if (high < 0 || low < 0) {
      throw invalidValue('a uuid as lowercase hyphenated text');
    }
    bytes[offset + index] = (high << 4) | low;
  }
}

/** Gets the value of the lowercase hex digit with the character `code`, or -1. */
function lowerHexValue(code: number): number {
  if (code >= 48 && code <= 57) {
    return code - 48;
  }
  if (code >= 97 && code <= 102) {
    return code - 87;
  }
  return -1;
}

/** Gets the value of the hex digit with the character `code` of either case, or -1. */
function hexValue(code: number): number {
  return code >= 65 && code <= 70 ? code - 55 : lowerHexValue(code);
}

/**
 * Parses the `text` of a uuid in any form that Rust's `uuid` crate reads.
 *
 * - The result is lowercase and hyphenated.
 *
 * - The forms are 32 hex digits, hyphenated, braced and hyphenated, or `urn:uuid:` and hyphenated.
 * - The hex digits and `urn:uuid:` are in either case.
 * - Returns `undefined` when the `text` isn't a uuid.
 */
export function parseUuid(text: string): string | undefined {
  let hex: string;
  if (text.length === 32) {
    hex = text;
  } else if (text.length === 36) {
    hex = hyphenatedHex(text);
  } else if (text.length === 38 && text.startsWith('{') && text.endsWith('}')) {
    hex = hyphenatedHex(text.slice(1, 37));
  } else if (text.length === 45 && text.slice(0, 9).toLowerCase() === 'urn:uuid:') {
    hex = hyphenatedHex(text.slice(9));
  } else {
    return undefined;
  }
  if (hex.length !== 32) {
    return undefined;
  }
  let result: string = '';
  for (let index: number = 0; index < 32; index++) {
    const value: number = hexValue(hex.charCodeAt(index));
    if (value < 0) {
      return undefined;
    }
    if (index === 8 || index === 12 || index === 16 || index === 20) {
      result += '-';
    }
    result += '0123456789abcdef'[value]!;
  }
  return result;
}

/** Gets the 32 hex digits of a hyphenated uuid `text`, or `''` when a hyphen is out of place. */
function hyphenatedHex(text: string): string {
  const groups: string[] = text.split('-');
  const lens: number[] = [8, 4, 4, 4, 12];
  if (groups.length !== 5 || groups.some((group: string, index: number): boolean => group.length !== lens[index])) {
    return '';
  }
  return groups.join('');
}

/**
 * Gets the ISO 8601 calendar date of the `days` since 1970-01-01. (ex: `2026-11-22`)
 *
 * - A year before 0 or after 9999 has a sign and at least 4 digits. (ex: `-0001-01-01`)
 * - The calendar is the proleptic Gregorian calendar.
 */
export function dateText(days: number): string {
  const [year, month, day]: [number, number, number] = civilFromDays(days);
  const date: string = '-' + String(month).padStart(2, '0') + '-' + String(day).padStart(2, '0');
  if (year >= 0 && year <= 9999) {
    return String(year).padStart(4, '0') + date;
  }
  return (year < 0 ? '-' : '+') + String(Math.abs(year)).padStart(4, '0') + date;
}

/**
 * Gets the days since 1970-01-01 of the ISO 8601 calendar date `text`.
 *
 * - A year has at least 4 digits and no leading zero past those.
 * - A year has a sign when it isn't from 0 to 9999.
 * - Returns `undefined` when the `text` isn't a calendar day in the range of a `date`.
 */
export function parseDate(text: string): number | undefined {
  let sign: number = 0;
  let rest: string = text;
  if (text.startsWith('-')) {
    sign = -1;
    rest = text.slice(1);
  } else if (text.startsWith('+')) {
    sign = 1;
    rest = text.slice(1);
  }
  const parts: string[] = rest.split('-');
  if (parts.length !== 3) {
    return undefined;
  }
  const [yearText, monthText, dayText]: [string, string, string] = parts as [string, string, string];
  if (monthText.length !== 2 || dayText.length !== 2) {
    return undefined;
  }
  if (yearText.length < 4 || yearText.length > 7 || (yearText.length > 4 && yearText.startsWith('0'))) {
    return undefined;
  }
  if (!isDigits(yearText) || !isDigits(monthText) || !isDigits(dayText)) {
    return undefined;
  }
  const year: number = (sign === 0 ? 1 : sign) * Number(yearText);
  if ((sign !== 0) === (year >= 0 && year <= 9999)) {
    return undefined;
  }
  const month: number = Number(monthText);
  const day: number = Number(dayText);
  if (month < 1 || month > 12 || day === 0 || day > daysInMonth(year, month)) {
    return undefined;
  }
  const days: number = daysFromCivil(year, month, day);
  return days >= -2147483648 && days <= 2147483647 ? days : undefined;
}

/** Checks if the `text` is only ASCII digits, and at least one. */
function isDigits(text: string): boolean {
  if (text.length === 0) {
    return false;
  }
  for (let index: number = 0; index < text.length; index++) {
    const code: number = text.charCodeAt(index);
    if (code < 48 || code > 57) {
      return false;
    }
  }
  return true;
}

/** Gets the number of days in the `month` of the `year`. */
function daysInMonth(year: number, month: number): number {
  if (month === 2) {
    return year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0) ? 29 : 28;
  }
  return month === 4 || month === 6 || month === 9 || month === 11 ? 30 : 31;
}

/** Gets the days since 1970-01-01 of the `year`, the `month` and the `day`, by Howard Hinnant. */
function daysFromCivil(year: number, month: number, day: number): number {
  const y: number = month <= 2 ? year - 1 : year;
  const era: number = Math.floor(y / 400);
  const yearOfEra: number = y - era * 400;
  const dayOfYear: number = Math.floor((153 * (month > 2 ? month - 3 : month + 9) + 2) / 5) + day - 1;
  const dayOfEra: number = yearOfEra * 365 + Math.floor(yearOfEra / 4) - Math.floor(yearOfEra / 100) + dayOfYear;
  return era * 146_097 + dayOfEra - 719_468;
}

/** Gets the year, the month and the day of the `days` since 1970-01-01, by Howard Hinnant. */
function civilFromDays(days: number): [number, number, number] {
  const z: number = days + 719_468;
  const era: number = Math.floor(z / 146_097);
  const dayOfEra: number = z - era * 146_097;
  const yearOfEra: number = Math.floor(
    (dayOfEra - Math.floor(dayOfEra / 1460) + Math.floor(dayOfEra / 36_524) - Math.floor(dayOfEra / 146_096)) / 365,
  );
  const dayOfYear: number = dayOfEra - (365 * yearOfEra + Math.floor(yearOfEra / 4) - Math.floor(yearOfEra / 100));
  const shiftedMonth: number = Math.floor((5 * dayOfYear + 2) / 153);
  const day: number = dayOfYear - Math.floor((153 * shiftedMonth + 2) / 5) + 1;
  const month: number = shiftedMonth < 10 ? shiftedMonth + 3 : shiftedMonth - 9;
  const year: number = yearOfEra + era * 400 + (month <= 2 ? 1 : 0);
  return [year, month, day];
}

/**
 * Gets the ISO 8601 text of the time of day of the `nanos` since midnight. (ex: `13:45:00.5`)
 *
 * - The fraction of a second has no trailing zeros, and is left out when it is 0.
 */
export function timeOfDayText(nanos: number): string {
  const seconds: number = Math.floor(nanos / 1_000_000_000);
  const fraction: number = nanos - seconds * 1_000_000_000;
  const text: string =
    two(Math.floor(seconds / 3600)) + ':' + two(Math.floor(seconds / 60) % 60) + ':' + two(seconds % 60);
  if (fraction === 0) {
    return text;
  }
  return text + '.' + String(fraction).padStart(9, '0').replace(/0+$/, '');
}

/** Gets the 2 digits of the `value`. */
function two(value: number): string {
  return value < 10 ? '0' + value : String(value);
}

/**
 * Gets the nanoseconds since midnight of the ISO 8601 time of day `text`. (ex: `13:45:00.5`)
 *
 * - The hour, the minute and the second have 2 digits, and the fraction has 1 to 9 digits.
 * - Returns `undefined` when the `text` isn't a time of day.
 */
export function parseTimeOfDay(text: string): number | undefined {
  const point: number = text.indexOf('.');
  const time: string = point < 0 ? text : text.slice(0, point);
  const parts: string[] = time.split(':');
  if (parts.length !== 3 || parts.some((part: string): boolean => part.length !== 2 || !isDigits(part))) {
    return undefined;
  }
  const [hour, minute, second]: number[] = parts.map(Number) as [number, number, number];
  if (hour > 23 || minute > 59 || second > 59) {
    return undefined;
  }
  let nanos: number = 0;
  if (point >= 0) {
    const fraction: string = text.slice(point + 1);
    if (fraction.length === 0 || fraction.length > 9 || !isDigits(fraction)) {
      return undefined;
    }
    nanos = Number(fraction.padEnd(9, '0'));
  }
  return ((hour * 60 + minute) * 60 + second) * 1_000_000_000 + nanos;
}

/**
 * Compares the strings `a` and `b` by their UTF-8 bytes, which is the order of their code points.
 *
 * - The UTF-16 order of JavaScript differs where a surrogate pair is compared to a unit above it.
 */
export function compareStrings(a: string, b: string): number {
  if (a === b) {
    return 0;
  }
  const len: number = Math.min(a.length, b.length);
  for (let index: number = 0; index < len; index++) {
    const x: number = a.charCodeAt(index);
    const y: number = b.charCodeAt(index);
    if (x !== y) {
      if (x >= 0xd800 && x <= 0xdfff && y >= 0xe000) {
        return 1;
      }
      if (y >= 0xd800 && y <= 0xdfff && x >= 0xe000) {
        return -1;
      }
      return x < y ? -1 : 1;
    }
  }
  return a.length < b.length ? -1 : a.length > b.length ? 1 : 0;
}
