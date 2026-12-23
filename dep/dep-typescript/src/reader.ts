import { invalid, tooLong, tooShort } from './error.ts';
import { f16FromBits, isF16Bits } from './float16.ts';
import { Float128 } from './float128.ts';
import { checkUtf8, DAY_NANOS, decodeUtf8, uuidText } from './text.ts';

/**
 * A reader of encoded bytes, which checks each value as it reads it.
 *
 * - An offset is from the start of the bytes, and a value is read from its `start` to its `end`.
 * - The holder of a fixed-size value checks its length, so the read of the value doesn't.
 */
export class Reader {
  /** The bytes. */
  readonly bytes: Uint8Array;

  /** The view of the {@link bytes}. */
  readonly view: DataView;

  /**
   * Creates a new reader of the `bytes`.
   *
   * - A subclass of `Uint8Array` is read through a plain view, since the `slice` of a Node `Buffer` doesn't copy.
   */
  constructor(bytes: Uint8Array) {
    this.bytes =
      bytes.constructor === Uint8Array ? bytes : new Uint8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    this.view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  }

  /** Checks the value from the `start` to the `end` has the `size`, and gets its `start`. */
  exact(start: number, end: number, size: number): number {
    const len: number = end - start;
    if (len < size) {
      throw tooShort(size, len);
    }
    if (len > size) {
      throw tooLong(size, len);
    }
    return start;
  }

  /** Checks the bits of the byte at the `offset` after the `used` bits are 0. */
  unused(offset: number, used: number): void {
    if (this.bytes[offset]! >> used !== 0) {
      throw invalid('InvalidBitPadding');
    }
  }

  /** Reads the `bit` of the byte at the `offset`, where bit 0 is the least significant. */
  bit(offset: number, bit: number): boolean {
    return ((this.bytes[offset]! >> bit) & 1) !== 0;
  }

  /** Checks the `size` of bytes of an absent value at the `offset` are zeros. */
  absent(offset: number, size: number): undefined {
    for (let index: number = offset; index < offset + size; index++) {
      if (this.bytes[index] !== 0) {
        throw invalid('InvalidOptional');
      }
    }
    return undefined;
  }

  /**
   * Checks if the bytes from the `start` to the `end` are zeros.
   *
   * - Zeros are an absent value of a type whose value is never zeros.
   */
  isZero(start: number, end: number): boolean {
    for (let index: number = start; index < end; index++) {
      if (this.bytes[index] !== 0) {
        return false;
      }
    }
    return true;
  }

  /** Checks the value bit of an absent `bool` is 0. */
  absentBit(offset: number, bit: number): undefined {
    if (this.bit(offset, bit)) {
      throw invalid('InvalidOptional');
    }
    return undefined;
  }

  /** Checks the entry of an absent value from the `start` to the `end` is empty. */
  empty(start: number, end: number): undefined {
    if (start !== end) {
      throw invalid('InvalidOptional');
    }
    return undefined;
  }

  /**
   * Checks the header and the end list of a variable-size struct, and gets the offset of its end list.
   *
   * - The end list is at the `ends` offset of the struct, and has the `count` of ends.
   * - Each end is from the start of the end list, after the start of its entry and within the struct.
   */
  tail(start: number, end: number, ends: number, count: number): number {
    const len: number = end - start;
    const size: number = ends + 4 * count;
    if (len < size) {
      throw tooShort(size, len);
    }
    if (len > 0xffff_ffff) {
      throw invalid('TooLarge');
    }
    this.ends(start + ends, end, count);
    return start + ends;
  }

  /**
   * Checks the `count` of ends of the end list at the `offset`, whose values go to the `end`.
   *
   * - The first value starts after the end list.
   * - Each end is after the start of its value, and at most the `end`.
   */
  ends(offset: number, end: number, count: number): void {
    const view: DataView = this.view;
    const len: number = end - offset;
    let start: number = 4 * count;
    for (let index: number = 0; index < count; index++) {
      const next: number = view.getUint32(offset + 4 * index, true);
      if (next < start || next > len) {
        throw invalid('InvalidEnd');
      }
      start = next;
    }
  }

  /** Reads the end at the `index` of the end list at the `offset`, from the start of the bytes. */
  end(offset: number, index: number): number {
    return offset + this.view.getUint32(offset + 4 * index, true);
  }

  /** Reads a `bool` byte. */
  bool(offset: number): boolean {
    const byte: number = this.bytes[offset]!;
    if (byte > 1) {
      throw invalid('InvalidBool');
    }
    return byte === 1;
  }

  /** Reads a `u8`. */
  u8(offset: number): number {
    return this.bytes[offset]!;
  }

  /** Reads a `u16`. */
  u16(offset: number): number {
    return this.view.getUint16(offset, true);
  }

  /** Reads a `u32`. */
  u32(offset: number): number {
    return this.view.getUint32(offset, true);
  }

  /** Reads a `u64`. */
  u64(offset: number): bigint {
    return this.view.getBigUint64(offset, true);
  }

  /** Reads a `u128`. */
  u128(offset: number): bigint {
    return (this.view.getBigUint64(offset + 8, true) << 64n) | this.view.getBigUint64(offset, true);
  }

  /** Reads an `i8`. */
  i8(offset: number): number {
    return this.view.getInt8(offset);
  }

  /** Reads an `i16`. */
  i16(offset: number): number {
    return this.view.getInt16(offset, true);
  }

  /** Reads an `i32`. */
  i32(offset: number): number {
    return this.view.getInt32(offset, true);
  }

  /** Reads an `i64`. */
  i64(offset: number): bigint {
    return this.view.getBigInt64(offset, true);
  }

  /** Reads an `i128`. */
  i128(offset: number): bigint {
    return (this.view.getBigInt64(offset + 8, true) << 64n) | this.view.getBigUint64(offset, true);
  }

  /** Reads an `f16`, which is never `-0` or a NaN but the one NaN. */
  f16(offset: number): number {
    const bits: number = this.view.getUint16(offset, true);
    if (!isF16Bits(bits)) {
      throw invalid('InvalidFloat');
    }
    return f16FromBits(bits);
  }

  /** Reads an `f32`, which is never `-0` or a NaN but the one NaN. */
  f32(offset: number): number {
    const bits: number = this.view.getUint32(offset, true);
    if (
      bits === 0x8000_0000 ||
      ((bits & 0x7f80_0000) === 0x7f80_0000 && (bits & 0x7f_ffff) !== 0 && bits !== 0x7fc0_0000)
    ) {
      throw invalid('InvalidFloat');
    }
    return this.view.getFloat32(offset, true);
  }

  /** Reads an `f64`, which is never `-0` or a NaN but the one NaN. */
  f64(offset: number): number {
    const value: number = this.view.getFloat64(offset, true);
    if (value === 0 ? this.view.getUint32(offset + 4, true) !== 0 : value !== value && !this.isF64Nan(offset)) {
      throw invalid('InvalidFloat');
    }
    return value;
  }

  /** Checks if the `f64` at the `offset` is the one NaN. */
  private isF64Nan(offset: number): boolean {
    return this.view.getUint32(offset, true) === 0 && this.view.getUint32(offset + 4, true) === 0x7ff8_0000;
  }

  /** Reads an `f128`, which is never `-0` or a NaN but the one NaN. */
  f128(offset: number): Float128 {
    const bits: bigint = this.u128(offset);
    if (!Float128.isValidBits(bits)) {
      throw invalid('InvalidFloat');
    }
    return Float128.fromBitsNormalized(bits);
  }

  /** Reads a `p8`, as a number from 0 to 1. */
  p8(offset: number): number {
    return this.bytes[offset]! / 0xff;
  }

  /** Reads a `p16`, as a number from 0 to 1. */
  p16(offset: number): number {
    return this.view.getUint16(offset, true) / 0xffff;
  }

  /** Reads a `p32`, as a number from 0 to 1. */
  p32(offset: number): number {
    return this.view.getUint32(offset, true) / 0xffff_ffff;
  }

  /** Reads a `char`, which is a Unicode scalar value. */
  char(offset: number): string {
    const code: number = this.view.getUint32(offset, true);
    if (code > 0x10_ffff || (code >= 0xd800 && code <= 0xdfff)) {
      throw invalid('InvalidChar');
    }
    return String.fromCodePoint(code);
  }

  /** Reads a `uuid`, as its lowercase hyphenated text. */
  uuid(offset: number): string {
    return uuidText(this.bytes, offset);
  }

  /** Reads a `string` from the `start` to the `end`, which is well-formed UTF-8. */
  string(start: number, end: number): string {
    return decodeUtf8(this.bytes, start, end);
  }

  /** Checks the `string` from the `start` to the `end` is well-formed UTF-8, without reading it. */
  utf8(start: number, end: number): void {
    checkUtf8(this.bytes, start, end);
  }

  /** Reads a `date`, as the days since 1970-01-01. */
  date(offset: number): number {
    return this.view.getInt32(offset, true);
  }

  /** Reads a `timeofday`, as the nanoseconds since midnight, which are less than a day. */
  timeOfDay(offset: number): number {
    const high: number = this.view.getUint32(offset + 4, true);
    const value: number = high * 0x1_0000_0000 + this.view.getUint32(offset, true);
    if (high >= 0x20_0000 || value >= DAY_NANOS) {
      throw invalid('InvalidTimeOfDay');
    }
    return value;
  }
}

/** The most levels a value nests, counting itself. */
export const MAX_LEVELS: number = 64;
