import { invalid, invalidValue } from './error.ts';
import { f16Bits } from './float16.ts';
import { Float128 } from './float128.ts';
import { DAY_NANOS, writeUuid } from './text.ts';

/** The most bytes of a variable-size value, and the largest end. */
const MAX_LEN: number = 0xffff_ffff;

/** The encoder of long strings. */
const UTF8_ENCODER: TextEncoder = new TextEncoder();

/**
 * A writer of encoded bytes, which grows as it writes.
 *
 * - Each write checks that the value is of its type, and fails when it isn't.
 * - The bytes past the {@link length} are zeros, so a writer that failed isn't written to again.
 * - A value is written once, front to back, and the ends before it are set once its length is known.
 */
export class Writer {
  /** The bytes, of which the first {@link length} are written. */
  bytes: Uint8Array;

  /** The view of the {@link bytes}. */
  view: DataView;

  /** The number of bytes written. */
  length: number;

  /** Creates a new writer with room for the `capacity` of bytes. */
  constructor(capacity: number = 64) {
    this.bytes = new Uint8Array(capacity);
    this.view = new DataView(this.bytes.buffer);
    this.length = 0;
  }

  /** Gets a copy of the bytes written. */
  finish(): Uint8Array {
    return this.bytes.slice(0, this.length);
  }

  /** Clears the writer, which is then like a new one. */
  clear(): void {
    this.bytes.fill(0, 0, this.length);
    this.length = 0;
  }

  /** Adds the `size` of zero bytes, and gets the offset of the first. */
  reserve(size: number): number {
    const offset: number = this.length;
    const length: number = offset + size;
    if (length > this.bytes.length) {
      this.grow(length);
    }
    this.length = length;
    return offset;
  }

  /** Grows the bytes to at least the `length`. */
  private grow(length: number): void {
    const bytes: Uint8Array = new Uint8Array(Math.max(length, this.bytes.length * 2));
    bytes.set(this.bytes.subarray(0, this.length));
    this.bytes = bytes;
    this.view = new DataView(bytes.buffer);
  }

  /** Sets the end at the `offset` to the `end`, as a distance from the `start` of its end list. */
  setEnd(offset: number, start: number): void {
    const end: number = this.length - start;
    if (end > MAX_LEN) {
      throw invalid('TooLarge');
    }
    this.view.setUint32(offset, end, true);
  }

  /** Checks the length of the variable-size value from the `start` is at most `u32::MAX`. */
  checkLen(start: number): void {
    if (this.length - start > MAX_LEN) {
      throw invalid('TooLarge');
    }
  }

  /** Writes a byte of bits. */
  byte(value: number): void {
    const offset: number = this.reserve(1);
    this.bytes[offset] = value;
  }

  /** Writes the `bytes`. */
  raw(bytes: Uint8Array): void {
    const offset: number = this.reserve(bytes.length);
    this.bytes.set(bytes, offset);
  }

  /** Writes a `bool` as a byte. */
  bool(value: boolean): void {
    const offset: number = this.reserve(1);
    this.bytes[offset] = bit(value);
  }

  /** Writes a `u8`. */
  u8(value: number): void {
    if ((value & 0xff) !== value) {
      throw invalidValue('a u8');
    }
    const offset: number = this.reserve(1);
    this.bytes[offset] = value;
  }

  /** Writes a `u16`. */
  u16(value: number): void {
    if ((value & 0xffff) !== value) {
      throw invalidValue('a u16');
    }
    const offset: number = this.reserve(2);
    this.view.setUint16(offset, value, true);
  }

  /** Writes a `u32`. */
  u32(value: number): void {
    if (value >>> 0 !== value) {
      throw invalidValue('a u32');
    }
    const offset: number = this.reserve(4);
    this.view.setUint32(offset, value, true);
  }

  /** Writes a `u64`. */
  u64(value: bigint): void {
    if (typeof value !== 'bigint' || BigInt.asUintN(64, value) !== value) {
      throw invalidValue('a u64 as a bigint');
    }
    const offset: number = this.reserve(8);
    this.view.setBigUint64(offset, value, true);
  }

  /** Writes a `u128`. */
  u128(value: bigint): void {
    if (typeof value !== 'bigint' || BigInt.asUintN(128, value) !== value) {
      throw invalidValue('a u128 as a bigint');
    }
    const offset: number = this.reserve(16);
    this.view.setBigUint64(offset, BigInt.asUintN(64, value), true);
    this.view.setBigUint64(offset + 8, value >> 64n, true);
  }

  /** Writes an `i8`. */
  i8(value: number): void {
    if ((value << 24) >> 24 !== value) {
      throw invalidValue('an i8');
    }
    const offset: number = this.reserve(1);
    this.bytes[offset] = value;
  }

  /** Writes an `i16`. */
  i16(value: number): void {
    if ((value << 16) >> 16 !== value) {
      throw invalidValue('an i16');
    }
    const offset: number = this.reserve(2);
    this.view.setInt16(offset, value, true);
  }

  /** Writes an `i32`. */
  i32(value: number): void {
    if ((value | 0) !== value) {
      throw invalidValue('an i32');
    }
    const offset: number = this.reserve(4);
    this.view.setInt32(offset, value, true);
  }

  /** Writes an `i64`. */
  i64(value: bigint): void {
    if (typeof value !== 'bigint' || BigInt.asIntN(64, value) !== value) {
      throw invalidValue('an i64 as a bigint');
    }
    const offset: number = this.reserve(8);
    this.view.setBigInt64(offset, value, true);
  }

  /** Writes an `i128`. */
  i128(value: bigint): void {
    if (typeof value !== 'bigint' || BigInt.asIntN(128, value) !== value) {
      throw invalidValue('an i128 as a bigint');
    }
    const offset: number = this.reserve(16);
    this.view.setBigUint64(offset, BigInt.asUintN(64, value), true);
    this.view.setBigInt64(offset + 8, value >> 64n, true);
  }

  /**
   * Writes an `f16`, rounded to the nearest `f16`.
   *
   * - A NaN is written as the one NaN, and `-0` as `0`.
   */
  f16(value: number): void {
    if (typeof value !== 'number') {
      throw invalidValue('an f16 as a number');
    }
    const offset: number = this.reserve(2);
    this.view.setUint16(offset, f16Bits(value), true);
  }

  /**
   * Writes an `f32`, rounded to the nearest `f32`.
   *
   * - A NaN is written as the one NaN, and `-0` as `0`.
   */
  f32(value: number): void {
    if (typeof value !== 'number') {
      throw invalidValue('an f32 as a number');
    }
    const offset: number = this.reserve(4);
    if (value !== value) {
      this.view.setUint32(offset, 0x7fc0_0000, true);
    } else {
      const rounded: number = Math.fround(value);
      if (rounded !== 0) {
        this.view.setFloat32(offset, rounded, true);
      }
    }
  }

  /**
   * Writes an `f64`.
   *
   * - A NaN is written as the one NaN, and `-0` as `0`.
   */
  f64(value: number): void {
    if (typeof value !== 'number') {
      throw invalidValue('an f64 as a number');
    }
    const offset: number = this.reserve(8);
    if (value !== value) {
      this.view.setUint32(offset + 4, 0x7ff8_0000, true);
    } else if (value !== 0) {
      this.view.setFloat64(offset, value, true);
    }
  }

  /** Writes an `f128`, which is a {@link Float128}. */
  f128(value: Float128): void {
    if (!(value instanceof Float128)) {
      throw invalidValue('an f128 as a Float128');
    }
    this.u128(value.bits);
  }

  /** Writes a `p8`, which is the nearest to the `value` from 0 to 1. */
  p8(value: number): void {
    const bits: number = probabilityBits(value, 0xff, 'a p8');
    const offset: number = this.reserve(1);
    this.bytes[offset] = bits;
  }

  /** Writes a `p16`, which is the nearest to the `value` from 0 to 1. */
  p16(value: number): void {
    const bits: number = probabilityBits(value, 0xffff, 'a p16');
    const offset: number = this.reserve(2);
    this.view.setUint16(offset, bits, true);
  }

  /** Writes a `p32`, which is the nearest to the `value` from 0 to 1. */
  p32(value: number): void {
    const bits: number = probabilityBits(value, 0xffff_ffff, 'a p32');
    const offset: number = this.reserve(4);
    this.view.setUint32(offset, bits, true);
  }

  /** Writes a `char`, which is a string of one code point that isn't a lone surrogate. */
  char(value: string): void {
    const offset: number = this.reserve(4);
    this.view.setUint32(offset, codePoint(value), true);
  }

  /** Writes a `uuid`, which is its lowercase hyphenated text. */
  uuid(value: string): void {
    const offset: number = this.reserve(16);
    writeUuid(value, this.bytes, offset);
  }

  /** Writes a `string`, which is well-formed, as its UTF-8 bytes. */
  string(value: string): void {
    if (typeof value !== 'string') {
      throw invalidValue('a string');
    }
    const len: number = value.length;
    if (len > 32) {
      if (!value.isWellFormed()) {
        throw invalidValue('a string with no lone surrogates');
      }
      this.reserve(len * 3);
      this.length -= len * 3;
      const written: number = UTF8_ENCODER.encodeInto(value, this.bytes.subarray(this.length)).written;
      this.length += written;
      return;
    }
    let offset: number = this.reserve(len * 3);
    const bytes: Uint8Array = this.bytes;
    for (let index: number = 0; index < len; index++) {
      let code: number = value.charCodeAt(index);
      if (code < 0x80) {
        bytes[offset++] = code;
      } else if (code < 0x800) {
        bytes[offset++] = 0xc0 | (code >> 6);
        bytes[offset++] = 0x80 | (code & 0x3f);
      } else if (code < 0xd800 || code > 0xdfff) {
        bytes[offset++] = 0xe0 | (code >> 12);
        bytes[offset++] = 0x80 | ((code >> 6) & 0x3f);
        bytes[offset++] = 0x80 | (code & 0x3f);
      } else {
        const low: number = value.charCodeAt(index + 1);
        if (code > 0xdbff || !(low >= 0xdc00 && low <= 0xdfff)) {
          throw invalidValue('a string with no lone surrogates');
        }
        index++;
        code = 0x10000 + ((code - 0xd800) << 10) + (low - 0xdc00);
        bytes[offset++] = 0xf0 | (code >> 18);
        bytes[offset++] = 0x80 | ((code >> 12) & 0x3f);
        bytes[offset++] = 0x80 | ((code >> 6) & 0x3f);
        bytes[offset++] = 0x80 | (code & 0x3f);
      }
    }
    this.length = offset;
  }

  /** Writes a `date`, which is the days since 1970-01-01. */
  date(value: number): void {
    if ((value | 0) !== value) {
      throw invalidValue('a date as the days since 1970-01-01');
    }
    const offset: number = this.reserve(4);
    this.view.setInt32(offset, value, true);
  }

  /** Writes a `timeofday`, which is the nanoseconds since midnight. */
  timeOfDay(value: number): void {
    if (!Number.isSafeInteger(value) || value < 0 || value >= DAY_NANOS) {
      throw invalidValue('a time of day as the nanoseconds since midnight');
    }
    const offset: number = this.reserve(8);
    this.view.setBigUint64(offset, BigInt(value), true);
  }
}

/** Gets the bit of the `value`, which is a `bool`. */
export function bit(value: boolean): number {
  if (value === true) {
    return 1;
  }
  if (value === false) {
    return 0;
  }
  throw invalidValue('a bool');
}

/**
 * Gets the bits of the probability of the `max` bits nearest to the `value`, which is from 0 to 1.
 *
 * - A tie rounds up, as Rust rounds it.
 */
export function probabilityBits(value: number, max: number, name: string): number {
  if (typeof value !== 'number' || !(value >= 0 && value <= 1)) {
    throw invalidValue(`${name} as a number from 0 to 1`);
  }
  return Math.round(value * max);
}

/**
 * Gets the code point of the `value` of a `char`.
 *
 * - The `value` is a string of one code point that isn't a lone surrogate.
 */
export function codePoint(value: string): number {
  if (typeof value !== 'string' || value.length === 0 || value.length > 2) {
    throw invalidValue('a char as a string of one code point');
  }
  const code: number = value.codePointAt(0)!;
  if ((code > 0xffff ? 2 : 1) !== value.length) {
    throw invalidValue('a char as a string of one code point');
  }
  if (code >= 0xd800 && code <= 0xdfff) {
    throw invalidValue('a char that is not a lone surrogate');
  }
  return code;
}
