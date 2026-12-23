/**
 * The codecs of the scalars: `bool`, the numbers, `char`, `uuid`, `string`, `bitset` and the times.
 *
 * - The JSON of each is the JSON of the Rust runtime.
 * - An integer of 64 bits or more is a `bigint`, and its JSON is text, so no reader loses precision.
 *
 * @module
 */

import { checkList, type MappedList } from './build.ts';
import type { Codec } from './codec.ts';
import { invalid, invalidJson, invalidValue } from './error.ts';
import { f32Text, f64Text } from './floats.ts';
import { type Json, JsonNumber, jsonType, stringJson } from './json.ts';
import type { Reader } from './reader.ts';
import {
  base64DecodedLength,
  compareStrings,
  dateText,
  decodeBase64,
  encodeBase64,
  parseDate,
  parseTimeOfDay,
  parseUuid,
  timeOfDayText,
} from './text.ts';
import { EncodedList, type ListView } from './views.ts';
import { bit, codePoint, type Writer } from './writer.ts';

/** The smallest `i64`. */
const I64_MIN: bigint = -(2n ** 63n);

/** The largest `u64`. */
const U64_MAX: bigint = 2n ** 64n - 1n;

/** Compares the numbers `a` and `b`, where a NaN is after every other number. */
export function compareNumbers(a: number, b: number): number {
  if (a < b) {
    return -1;
  }
  if (a > b) {
    return 1;
  }
  if (a === b) {
    return 0;
  }
  return a !== a ? (b !== b ? 0 : 1) : -1;
}

/** Compares the bigints `a` and `b`. */
export function compareBigints(a: bigint, b: bigint): number {
  return a < b ? -1 : a > b ? 1 : 0;
}

/** Compares the bools `a` and `b`, where `false` is first. */
export function compareBools(a: boolean, b: boolean): number {
  return a === b ? 0 : a ? 1 : -1;
}

/** Compares the bytes `a` and `b`, where a prefix is first. */
export function compareBytes(a: Uint8Array, b: Uint8Array): number {
  const len: number = Math.min(a.length, b.length);
  for (let index: number = 0; index < len; index++) {
    if (a[index] !== b[index]) {
      return a[index]! < b[index]! ? -1 : 1;
    }
  }
  return a.length < b.length ? -1 : a.length > b.length ? 1 : 0;
}

/**
 * Gets the integer of the JSON `number`, as Rust's `serde_json` reads it.
 *
 * - Returns `undefined` when `serde_json` reads a float.
 *
 * - An integer from `i64::MIN` to `u64::MAX` is an integer, but `-0` is a float.
 */
export function jsonInteger(number: JsonNumber): bigint | undefined {
  const text: string = number.text;
  if (!number.isInteger() || text === '-0' || text.length > 20) {
    return undefined;
  }
  const value: bigint = BigInt(text);
  return value >= I64_MIN && value <= U64_MAX ? value : undefined;
}

/**
 * Parses the `text` of a decimal integer: an optional `-` when `signed`, then digits.
 *
 * - Leading zeros are allowed and trimmed before converting to `bigint`.
 * - Returns `undefined` when the `text` isn't an integer or has more than `maxDigits` significant digits.
 */
function parseInteger(text: string, signed: boolean, maxDigits: number): bigint | undefined {
  const negative: boolean = signed && text.charCodeAt(0) === 0x2d;
  const start: number = negative ? 1 : 0;
  if (start === text.length) {
    return undefined;
  }
  for (let index: number = start; index < text.length; index++) {
    const code: number = text.charCodeAt(index);
    if (code < 0x30 || code > 0x39) {
      return undefined;
    }
  }
  let firstNonZero: number = start;
  while (firstNonZero < text.length && text.charCodeAt(firstNonZero) === 0x30) {
    firstNonZero++;
  }
  if (firstNonZero === text.length) {
    return 0n;
  }
  if (text.length - firstNonZero > maxDigits) {
    return undefined;
  }
  return BigInt((negative ? '-' : '') + text.slice(firstNonZero));
}

/**
 * Creates the codec of an integer of 32 bits or less, whose JSON is a number.
 *
 * - A JSON number is read as Rust's `serde_json` reads it, so a float or `-0` isn't an integer.
 * - A map key is the text of a JSON number, with no leading zeros.
 */
function smallInteger(
  name: string,
  size: number,
  min: number,
  max: number,
  write: (w: Writer, value: number) => void,
  read: (r: Reader, offset: number) => number,
): Codec<number, number> {
  const fromJson = (json: Json): number => {
    if (!(json instanceof JsonNumber)) {
      throw invalidJson(`expected ${name}, got ${jsonType(json)}`);
    }
    const value: bigint | undefined = jsonInteger(json);
    if (value === undefined) {
      throw invalidJson(`expected ${name}, got a float`);
    }
    if (value < min || value > max) {
      throw invalidJson(`expected ${name}, got ${value}`);
    }
    return Number(value);
  };
  return {
    size,
    key: {
      text: String,
      parse: (text: string): number => {
        if (!/^-?(0|[1-9][0-9]*)$/.test(text)) {
          throw invalidJson(`expected ${name} as a key, got ${stringJson(text)}`);
        }
        return fromJson(new JsonNumber(text));
      },
    },
    write: (w: Writer, value: number): void => write(w, value),
    read: (r: Reader, start: number): number => read(r, start),
    check: (): void => {},
    view: (r: Reader, start: number): number => read(r, start),
    compare: compareNumbers,
    toJson: String,
    readJson: fromJson,
  };
}

/**
 * Creates the codec of an integer of 64 bits or more, which is a `bigint` whose JSON is text.
 *
 * - The JSON text is read as Rust's `str::parse` reads it.
 * - The JSON number is read as `serde_json` reads it.
 */
function bigInteger(
  name: string,
  size: number,
  bits: number,
  signed: boolean,
  write: (w: Writer, value: bigint) => void,
  read: (r: Reader, offset: number) => bigint,
): Codec<bigint, bigint> {
  const min: bigint = signed ? -(2n ** BigInt(bits - 1)) : 0n;
  const max: bigint = signed ? 2n ** BigInt(bits - 1) - 1n : 2n ** BigInt(bits) - 1n;
  const maxDigits: number = bits <= 64 ? 20 : 39;
  const fromText = (text: string): bigint => {
    const value: bigint | undefined = parseInteger(text, signed, maxDigits);
    if (value === undefined || value < min || value > max) {
      throw invalidJson(`expected ${name} as text, got ${stringJson(text)}`);
    }
    return value;
  };
  return {
    size,
    key: { text: String, parse: fromText },
    write: (w: Writer, value: bigint): void => write(w, value),
    read: (r: Reader, start: number): bigint => read(r, start),
    check: (): void => {},
    view: (r: Reader, start: number): bigint => read(r, start),
    compare: compareBigints,
    toJson: (value: bigint): string => '"' + value + '"',
    readJson: (json: Json): bigint => {
      if (typeof json === 'string') {
        return fromText(json);
      }
      if (!(json instanceof JsonNumber)) {
        throw invalidJson(`expected ${name} as text or a number, got ${jsonType(json)}`);
      }
      const value: bigint | undefined = jsonInteger(json);
      if (value === undefined || value < min || value > max) {
        throw invalidJson(`expected ${name}, got ${json.text}`);
      }
      return value;
    },
  };
}

/** The codec of a `bool`, which is a byte on its own and a bit in a list, an array or a struct. */
export const bool: Codec<boolean, boolean> = {
  size: 1,
  kind: 'bool',
  write: (w: Writer, value: boolean): void => w.bool(value),
  read: (r: Reader, start: number): boolean => r.bool(start),
  check: (r: Reader, start: number): void => void r.bool(start),
  view: (r: Reader, start: number): boolean => r.bool(start),
  compare: compareBools,
  toJson: (value: boolean): string => (bit(value) === 1 ? 'true' : 'false'),
  readJson: (json: Json): boolean => {
    if (typeof json !== 'boolean') {
      throw invalidJson(`expected a bool, got ${jsonType(json)}`);
    }
    return json;
  },
};

/** The codec of a `u8`. */
export const u8: Codec<number, number> = smallInteger(
  'a u8',
  1,
  0,
  0xff,
  (w: Writer, value: number): void => w.u8(value),
  (r: Reader, offset: number): number => r.u8(offset),
);

/** The codec of a `u16`. */
export const u16: Codec<number, number> = smallInteger(
  'a u16',
  2,
  0,
  0xffff,
  (w: Writer, value: number): void => w.u16(value),
  (r: Reader, offset: number): number => r.u16(offset),
);

/** The codec of a `u32`. */
export const u32: Codec<number, number> = smallInteger(
  'a u32',
  4,
  0,
  0xffff_ffff,
  (w: Writer, value: number): void => w.u32(value),
  (r: Reader, offset: number): number => r.u32(offset),
);

/** The codec of an `i8`. */
export const i8: Codec<number, number> = smallInteger(
  'an i8',
  1,
  -0x80,
  0x7f,
  (w: Writer, value: number): void => w.i8(value),
  (r: Reader, offset: number): number => r.i8(offset),
);

/** The codec of an `i16`. */
export const i16: Codec<number, number> = smallInteger(
  'an i16',
  2,
  -0x8000,
  0x7fff,
  (w: Writer, value: number): void => w.i16(value),
  (r: Reader, offset: number): number => r.i16(offset),
);

/** The codec of an `i32`. */
export const i32: Codec<number, number> = smallInteger(
  'an i32',
  4,
  -0x8000_0000,
  0x7fff_ffff,
  (w: Writer, value: number): void => w.i32(value),
  (r: Reader, offset: number): number => r.i32(offset),
);

/** The codec of a `u64`, which is a `bigint`. */
export const u64: Codec<bigint, bigint> = bigInteger(
  'a u64',
  8,
  64,
  false,
  (w: Writer, value: bigint): void => w.u64(value),
  (r: Reader, offset: number): bigint => r.u64(offset),
);

/** The codec of a `u128`, which is a `bigint`. */
export const u128: Codec<bigint, bigint> = bigInteger(
  'a u128',
  16,
  128,
  false,
  (w: Writer, value: bigint): void => w.u128(value),
  (r: Reader, offset: number): bigint => r.u128(offset),
);

/** The codec of an `i64`, which is a `bigint`. */
export const i64: Codec<bigint, bigint> = bigInteger(
  'an i64',
  8,
  64,
  true,
  (w: Writer, value: bigint): void => w.i64(value),
  (r: Reader, offset: number): bigint => r.i64(offset),
);

/** The codec of an `i128`, which is a `bigint`. */
export const i128: Codec<bigint, bigint> = bigInteger(
  'an i128',
  16,
  128,
  true,
  (w: Writer, value: bigint): void => w.i128(value),
  (r: Reader, offset: number): bigint => r.i128(offset),
);

/** Gets the JSON text of the `value` of a float, with the `text` function for a finite value. */
export function floatJson(value: number, text: (value: number) => string): string {
  if (value === value && value !== Infinity && value !== -Infinity) {
    return text(value);
  }
  return value !== value ? '"NaN"' : value > 0 ? '"Infinity"' : '"-Infinity"';
}

/**
 * Reads a float from the `json`: a number, or the text of a value that isn't finite. (ex: `"NaN"`)
 *
 * - The number is read as an `f64` and then rounded with `round`, as Rust's `serde_json` reads it.
 * - An integer is rounded from its exact value.
 * - A finite number that rounds to an infinity isn't a value.
 */
export function readFloat(
  json: Json,
  name: string,
  round: (value: number) => number,
  roundInteger: (value: bigint) => number,
): number {
  if (typeof json === 'string') {
    if (json === 'NaN') {
      return NaN;
    }
    if (json === 'Infinity') {
      return Infinity;
    }
    if (json === '-Infinity') {
      return -Infinity;
    }
    throw invalidJson(`expected ${name}, got ${stringJson(json)}`);
  }
  if (!(json instanceof JsonNumber)) {
    throw invalidJson(`expected ${name}, got ${jsonType(json)}`);
  }
  const integer: bigint | undefined = jsonInteger(json);
  let rounded: number;
  if (integer !== undefined) {
    rounded = roundInteger(integer);
  } else {
    const value: number = Number(json.text);
    if (value === Infinity || value === -Infinity) {
      throw invalidJson(`expected ${name}, got a number out of range`);
    }
    rounded = round(value);
  }
  if (rounded === Infinity || rounded === -Infinity) {
    throw invalidJson(`expected ${name}, got ${json.text}`);
  }
  return rounded === 0 ? 0 : rounded;
}

/**
 * Rounds the integer `value` to the nearest `f32`, with a tie going to the even one.
 *
 * - An integer of more than 53 bits is rounded once, from its exact value, not through an `f64`.
 */
function integerToF32(value: bigint): number {
  const magnitude: bigint = value < 0n ? -value : value;
  if (magnitude < 2n ** 53n) {
    return Math.fround(Number(value));
  }
  const shift: bigint = BigInt(magnitude.toString(2).length - 24);
  let mantissa: bigint = magnitude >> shift;
  const rest: bigint = magnitude - (mantissa << shift);
  const half: bigint = 1n << (shift - 1n);
  if (rest > half || (rest === half && (mantissa & 1n) === 1n)) {
    mantissa += 1n;
  }
  const rounded: number = Number(mantissa) * 2 ** Number(shift);
  return value < 0n ? -rounded : rounded;
}

/** The codec of an `f32`, which is a number rounded to an `f32` when it is written. */
export const f32: Codec<number, number> = {
  size: 4,
  write: (w: Writer, value: number): void => w.f32(value),
  read: (r: Reader, start: number): number => r.f32(start),
  check: (r: Reader, start: number): void => void r.f32(start),
  view: (r: Reader, start: number): number => r.f32(start),
  compare: (a: number, b: number): number => compareNumbers(Math.fround(a), Math.fround(b)),
  toJson: (value: number): string => floatJson(Math.fround(value), f32Text),
  readJson: (json: Json): number => readFloat(json, 'an f32', Math.fround, integerToF32),
};

/** The codec of an `f64`. */
export const f64: Codec<number, number> = {
  size: 8,
  write: (w: Writer, value: number): void => w.f64(value),
  read: (r: Reader, start: number): number => r.f64(start),
  check: (r: Reader, start: number): void => void r.f64(start),
  view: (r: Reader, start: number): number => r.f64(start),
  compare: compareNumbers,
  toJson: (value: number): string => floatJson(value, f64Text),
  readJson: (json: Json): number => readFloat(json, 'an f64', (value: number): number => value, Number),
};

/** Reads a `char` from the `text`, which is one code point that is not a lone surrogate. */
function parseChar(text: string): string {
  const code: number | undefined = text.codePointAt(0);
  if (code === undefined || (code > 0xffff ? 2 : 1) !== text.length || (code >= 0xd800 && code <= 0xdfff)) {
    throw invalidJson(`expected a char, got ${stringJson(text)}`);
  }
  return text;
}

/** The codec of a `char`, which is a string of one code point. */
export const char: Codec<string, string> = {
  size: 4,
  key: { text: (value: string): string => value, parse: parseChar },
  write: (w: Writer, value: string): void => w.char(value),
  read: (r: Reader, start: number): string => r.char(start),
  check: (r: Reader, start: number): void => void r.char(start),
  view: (r: Reader, start: number): string => r.char(start),
  compare: (a: string, b: string): number => compareNumbers(codePoint(a), codePoint(b)),
  toJson: (value: string): string => {
    codePoint(value);
    return stringJson(value);
  },
  readJson: (json: Json): string => parseChar(readString(json, 'a char')),
};

/** Reads the text of the `json`, which is a string, for the type of the `name`. */
export function readString(json: Json, name: string): string {
  if (typeof json !== 'string') {
    throw invalidJson(`expected ${name}, got ${jsonType(json)}`);
  }
  return json;
}

/** Checks the `value` is a well-formed string, and gets it. */
function wellFormed(value: string): string {
  if (typeof value !== 'string') {
    throw invalidValue('a string');
  }
  if (!value.isWellFormed()) {
    throw invalidValue('a string with no lone surrogates');
  }
  return value;
}

/** The codec of a `string`, which is well-formed. */
export const string: Codec<string, string> = {
  size: -1,
  key: { text: wellFormed, parse: (text: string): string => text },
  write: (w: Writer, value: string): void => w.string(value),
  read: (r: Reader, start: number, end: number): string => r.string(start, end),
  check: (r: Reader, start: number, end: number): void => r.utf8(start, end),
  view: (r: Reader, start: number, end: number): string => r.string(start, end),
  compare: compareStrings,
  toJson: (value: string): string => stringJson(wellFormed(value)),
  readJson: (json: Json): string => readString(json, 'a string'),
};

/** Reads a `uuid` from its `text`, in any form of Rust's `uuid` crate. */
function readUuid(text: string): string {
  const uuid: string | undefined = parseUuid(text);
  if (uuid === undefined) {
    throw invalidJson(`expected a uuid, got ${stringJson(text)}`);
  }
  return uuid;
}

/** Checks the `value` is a lowercase hyphenated uuid, and gets it. */
function checkUuid(value: string): string {
  if (typeof value !== 'string' || parseUuid(value) !== value) {
    throw invalidValue('a uuid as lowercase hyphenated text');
  }
  return value;
}

/** The codec of a `uuid`, which is its lowercase hyphenated text. */
export const uuid: Codec<string, string> = {
  size: 16,
  key: { text: checkUuid, parse: readUuid },
  write: (w: Writer, value: string): void => w.uuid(value),
  read: (r: Reader, start: number): string => r.uuid(start),
  check: (): void => {},
  view: (r: Reader, start: number): string => r.uuid(start),
  compare: (a: string, b: string): number => compareStrings(checkUuid(a), checkUuid(b)),
  toJson: (value: string): string => '"' + checkUuid(value) + '"',
  readJson: (json: Json): string => readUuid(readString(json, 'a uuid')),
};

/** Checks the `value` is a `date`, and gets it. */
function checkDate(value: number): number {
  if ((value | 0) !== value) {
    throw invalidValue('a date as the days since 1970-01-01');
  }
  return value;
}

/** Reads a `date` from its ISO 8601 `text`. */
function readDate(text: string): number {
  const days: number | undefined = parseDate(text);
  if (days === undefined) {
    throw invalidJson(`expected an ISO 8601 calendar date, got ${stringJson(text)}`);
  }
  return days;
}

/** The codec of a `date`: the days since 1970-01-01, and ISO 8601 text in JSON. */
export const date: Codec<number, number> = {
  size: 4,
  key: { text: (value: number): string => dateText(checkDate(value)), parse: readDate },
  write: (w: Writer, value: number): void => w.date(value),
  read: (r: Reader, start: number): number => r.date(start),
  check: (): void => {},
  view: (r: Reader, start: number): number => r.date(start),
  compare: compareNumbers,
  toJson: (value: number): string => '"' + dateText(checkDate(value)) + '"',
  readJson: (json: Json): number => readDate(readString(json, 'a date')),
};

/** Checks the `value` is a `timeofday`, and gets it. */
function checkTimeOfDay(value: number): number {
  if (!Number.isSafeInteger(value) || value < 0 || value >= 86_400_000_000_000) {
    throw invalidValue('a time of day as the nanoseconds since midnight');
  }
  return value;
}

/** Reads a `timeofday` from its ISO 8601 `text`. */
function readTimeOfDay(text: string): number {
  const nanos: number | undefined = parseTimeOfDay(text);
  if (nanos === undefined) {
    throw invalidJson(`expected an ISO 8601 time of day, got ${stringJson(text)}`);
  }
  return nanos;
}

/** The codec of a `timeofday`: the nanoseconds since midnight, and ISO 8601 text in JSON. */
export const timeOfDay: Codec<number, number> = {
  size: 8,
  key: { text: (value: number): string => timeOfDayText(checkTimeOfDay(value)), parse: readTimeOfDay },
  write: (w: Writer, value: number): void => w.timeOfDay(value),
  read: (r: Reader, start: number): number => r.timeOfDay(start),
  check: (r: Reader, start: number): void => void r.timeOfDay(start),
  view: (r: Reader, start: number): number => r.timeOfDay(start),
  compare: compareNumbers,
  toJson: (value: number): string => '"' + timeOfDayText(checkTimeOfDay(value)) + '"',
  readJson: (json: Json): number => readTimeOfDay(readString(json, 'a time of day')),
};

/** The codec of a `nanotime`, which is the nanoseconds since 1970-01-01 00:00:00 UTC. */
export const nanotime: Codec<bigint, bigint> = i64;

/** The codec of a `microtime`, which is the microseconds since 1970-01-01 00:00:00 UTC. */
export const microtime: Codec<bigint, bigint> = i64;

/** The codec of a `millitime`, which is the milliseconds since 1970-01-01 00:00:00 UTC. */
export const millitime: Codec<bigint, bigint> = i64;

/** The codec of a `duration`, which is nanoseconds. */
export const duration: Codec<bigint, bigint> = i64;

/** Checks the `value` is a list of `bool` values, and gets it. */
export function checkBools(value: boolean[]): boolean[] {
  if (!Array.isArray(value)) {
    throw invalidValue('an array of bools');
  }
  for (const element of value) {
    bit(element);
  }
  return value;
}

/**
 * Writes the `count` of `values` as bits, 8 to a byte from the least significant bit.
 *
 * - The `marker` bit is after them when there is one.
 */
export function writeBits(w: Writer, count: number, values: Iterable<boolean>, marker: boolean): void {
  const offset: number = w.reserve(Math.ceil((count + (marker ? 1 : 0)) / 8));
  const bytes: Uint8Array = w.bytes;
  let index: number = 0;
  for (const value of values) {
    if (bit(value) === 1) {
      bytes[offset + (index >>> 3)]! |= 1 << (index & 7);
    }
    index++;
  }
  if (marker) {
    bytes[offset + (count >>> 3)]! |= 1 << (count & 7);
  }
}

/** Reads the `count` of bits from the `start`, 8 to a byte from the least significant bit. */
export function readBits(r: Reader, start: number, count: number): boolean[] {
  const bytes: Uint8Array = r.bytes;
  const values: boolean[] = new Array<boolean>(count);
  for (let index: number = 0; index < count; index++) {
    values[index] = ((bytes[start + (index >>> 3)]! >> (index & 7)) & 1) === 1;
  }
  return values;
}

/** Compares the lists of bools `a` and `b`, where a prefix is first. */
export function compareBoolLists(a: boolean[], b: boolean[]): number {
  const len: number = Math.min(a.length, b.length);
  for (let index: number = 0; index < len; index++) {
    if (a[index] !== b[index]) {
      return a[index] ? 1 : -1;
    }
  }
  return a.length < b.length ? -1 : a.length > b.length ? 1 : 0;
}

/** Gets the JSON text of a list of bools. */
export function boolsJson(values: boolean[]): string {
  return '[' + checkBools(values).join(',') + ']';
}

/** Reads a list of bools from the `json`. */
export function readBools(json: Json): boolean[] {
  if (!Array.isArray(json)) {
    throw invalidJson(`expected an array of bools, got ${jsonType(json)}`);
  }
  return json.map((element: Json): boolean => bool.readJson(element, 0));
}

/**
 * Checks the bits of a bitset from the `start` to the `end`, and gets their number.
 *
 * - The last byte has the marker bit after the last bit, and is never 0.
 */
export function bitsetLength(r: Reader, start: number, end: number): number {
  if (start === end) {
    return 0;
  }
  const byteLen: number = end - start;
  const last: number = r.bytes[end - 1]!;
  if (last === 0 || (byteLen === 1 && last === 1)) {
    throw invalid('InvalidBitPadding');
  }
  if (byteLen > 0x1fff_ffff) {
    throw invalid('TooLarge');
  }
  return (byteLen - 1) * 8 + 31 - Math.clz32(last);
}

/**
 * The codec of a `bitset`, and of a list of `bool` values, which is an array of bools.
 *
 * - The bits are 8 to a byte from the least significant bit.
 * - The last bit is followed by a 1 bit, and then 0 bits to the end of its byte.
 * - No bits are no bytes.
 */
export const bitset: Codec<boolean[], ListView<boolean>> = {
  size: -1,
  write: (w: Writer, value: boolean[]): void => {
    const values: boolean[] | MappedList<boolean> = checkList(value, 'an array of bools');
    if (values.length > 0) {
      writeBits(w, values.length, values, true);
    }
  },
  read: (r: Reader, start: number, end: number): boolean[] => readBits(r, start, bitsetLength(r, start, end)),
  check: (r: Reader, start: number, end: number): void => void bitsetLength(r, start, end),
  view: (r: Reader, start: number, end: number): ListView<boolean> =>
    new EncodedList<boolean>(r, undefined, start, end, 0, bitsetLength(r, start, end)),
  compare: compareBoolLists,
  toJson: boolsJson,
  readJson: readBools,
};

/** Checks the `value` is bytes, and gets them. */
function checkBytes(value: Uint8Array): Uint8Array {
  if (!(value instanceof Uint8Array)) {
    throw invalidValue('a Uint8Array');
  }
  return value;
}

/** Reads bytes from the `json`, which is their base-64 text. */
export function readBase64(json: Json): Uint8Array {
  const text: string = readString(json, 'bytes as base-64 text');
  const bytes: Uint8Array | undefined = decodeBase64(text);
  if (bytes === undefined) {
    throw invalidJson(`expected bytes as base-64 text, got ${stringJson(text)}`);
  }
  return bytes;
}

/** The codec of a list of `u8` values, which are bytes, and whose JSON is their base-64 text. */
export const bytes: Codec<Uint8Array, Uint8Array> = {
  size: -1,
  write: (w: Writer, value: Uint8Array): void => w.raw(checkBytes(value)),
  read: (r: Reader, start: number, end: number): Uint8Array => r.bytes.slice(start, end),
  check: (): void => {},
  view: (r: Reader, start: number, end: number): Uint8Array => r.bytes.subarray(start, end),
  compare: compareBytes,
  toJson: (value: Uint8Array): string => '"' + encodeBase64(checkBytes(value)) + '"',
  readJson: readBase64,
};

/** Creates the codec of an array of the `len` of `u8` values: bytes, and base-64 text in JSON. */
export function byteArray(len: number): Codec<Uint8Array, Uint8Array> {
  const checkLen = (value: Uint8Array): Uint8Array => {
    if (checkBytes(value).length !== len) {
      throw invalidValue(`${len} bytes`);
    }
    return value;
  };
  return {
    size: len,
    write: (w: Writer, value: Uint8Array): void => w.raw(checkLen(value)),
    read: (r: Reader, start: number): Uint8Array => r.bytes.slice(start, start + len),
    check: (): void => {},
    view: (r: Reader, start: number): Uint8Array => r.bytes.subarray(start, start + len),
    compare: compareBytes,
    toJson: (value: Uint8Array): string => '"' + encodeBase64(checkLen(value)) + '"',
    readJson: (json: Json): Uint8Array => {
      const text: string = readString(json, 'bytes as base-64 text');
      const decodedLen: number | undefined = base64DecodedLength(text);
      if (decodedLen === undefined) {
        throw invalidJson(`expected bytes as base-64 text, got ${stringJson(text)}`);
      }
      if (decodedLen !== len) {
        throw invalidJson(`expected ${len} bytes, got ${decodedLen}`);
      }
      const value: Uint8Array | undefined = decodeBase64(text);
      if (value === undefined) {
        throw invalidJson(`expected bytes as base-64 text, got ${stringJson(text)}`);
      }
      return value;
    },
  };
}
