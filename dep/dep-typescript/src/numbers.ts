/**
 * The codecs of `f16`, `f128`, `fixed<P, S>`, the probabilities and `bigint`.
 *
 * - The JSON of each is the JSON of the Rust runtime.
 * - An `f128` is a {@link Float128}, a `fixed<P, S>` and a `bigint` are a `bigint`, and the others a number.
 *
 * @module
 */

import type { Codec } from './codec.ts';
import { invalid, invalidJson, invalidValue } from './error.ts';
import { f16Round, f16Text } from './float16.ts';
import { Float128 } from './float128.ts';
import { f64Text } from './floats.ts';
import { type Json, JsonNumber, jsonType, stringJson } from './json.ts';
import type { Reader } from './reader.ts';
import { compareBigints, compareNumbers, floatJson, jsonInteger, readFloat, readString } from './scalars.ts';
import { probabilityBits, type Writer } from './writer.ts';

/**
 * The codec of an `f16`, which is a number rounded to an `f16` when it is written.
 *
 * - Its JSON is the shortest number that is read back as it. (ex: `0.1`, not `0.0999755859375`)
 */
export const f16: Codec<number, number> = {
  size: 2,
  write: (w: Writer, value: number): void => w.f16(value),
  read: (r: Reader, start: number): number => r.f16(start),
  check: (r: Reader, start: number): void => void r.f16(start),
  view: (r: Reader, start: number): number => r.f16(start),
  compare: (a: number, b: number): number => compareNumbers(f16Round(a), f16Round(b)),
  toJson: (value: number): string => floatJson(f16Round(value), f16Text),
  readJson: (json: Json): number =>
    readFloat(json, 'an f16', f16Round, (value: bigint): number => f16Round(Number(value))),
};

/** Checks the `value` is a {@link Float128}, and gets it. */
function checkFloat128(value: Float128): Float128 {
  if (!(value instanceof Float128)) {
    throw invalidValue('an f128 as a Float128');
  }
  return value;
}

/**
 * The codec of an `f128`, which is a {@link Float128}.
 *
 * - Its JSON is the text of its shortest decimal, so no precision is lost. (ex: `"0.1"`)
 * - A JSON number isn't read, since it would be read as an `f64` and lose precision.
 */
export const f128: Codec<Float128, Float128> = {
  size: 16,
  write: (w: Writer, value: Float128): void => w.f128(value),
  read: (r: Reader, start: number): Float128 => r.f128(start),
  check: (r: Reader, start: number): void => void r.f128(start),
  view: (r: Reader, start: number): Float128 => r.f128(start),
  compare: (a: Float128, b: Float128): number => checkFloat128(a).compare(checkFloat128(b)),
  toJson: (value: Float128): string => '"' + checkFloat128(value).toString() + '"',
  readJson: (json: Json): Float128 => {
    const text: string = readString(json, 'an f128 as text');
    const value: Float128 | undefined = Float128.parse(text);
    if (value === undefined) {
      throw invalidJson(`expected an f128, got ${stringJson(text)}`);
    }
    return value;
  },
};

/** The codec of a `fixed<P, S>`, which is its scaled `bigint`: the decimal times `10^S`. */
export interface Fixed extends Codec<bigint, bigint> {
  /** The number of digits, `P`. */
  readonly precision: number;

  /** The number of digits after the point, `S`. */
  readonly scale: number;

  /**
   * Gets the text of the decimal of the scaled `value`. (ex: `12.50` for `1250n` of `fixed<10, 2>`)
   *
   * - It has exactly `S` digits after the point, and no point when `S` is 0.
   */
  text(value: bigint): string;

  /**
   * Parses the text of a decimal to its scaled value, and is `undefined` when it isn't a decimal of the type.
   *
   * - The text is an optional `-`, digits, and then an optional `.` and from 1 to `S` digits.
   * - Nothing is rounded, so text with more digits after the point isn't a decimal of the type.
   */
  parse(text: string): bigint | undefined;

  /** Gets the number nearest to the decimal of the scaled `value`. */
  toNumber(value: bigint): number;
}

/** Gets the text of the decimal of the `scaled` integer with the `scale` digits after the point. */
function fixedText(scaled: bigint, scale: number): string {
  const digits: string = String(scaled < 0n ? -scaled : scaled).padStart(scale + 1, '0');
  const point: number = digits.length - scale;
  const sign: string = scaled < 0n ? '-' : '';
  return scale === 0 ? sign + digits : sign + digits.slice(0, point) + '.' + digits.slice(point);
}

/** Parses the `text` of a decimal with at most `precision` digits and `scale` fractional digits. */
function parseFixed(text: string, precision: number, scale: number): bigint | undefined {
  let index: number = 0;
  const negative: boolean = text.charCodeAt(0) === 0x2d;
  if (negative) {
    index = 1;
  }
  const intStart: number = index;
  while (index < text.length) {
    const code: number = text.charCodeAt(index);
    if (code < 0x30 || code > 0x39) {
      break;
    }
    index++;
  }
  const intEnd: number = index;
  if (intEnd === intStart) {
    return undefined;
  }
  let fracStart: number = index;
  let fracEnd: number = index;
  if (index < text.length) {
    if (text.charCodeAt(index) !== 0x2e) {
      return undefined;
    }
    fracStart = index + 1;
    index = fracStart;
    while (index < text.length) {
      const code: number = text.charCodeAt(index);
      if (code < 0x30 || code > 0x39) {
        return undefined;
      }
      index++;
    }
    fracEnd = index;
    if (fracEnd === fracStart || fracEnd - fracStart > scale) {
      return undefined;
    }
  }
  let firstNonZero: number = intStart;
  while (firstNonZero < intEnd && text.charCodeAt(firstNonZero) === 0x30) {
    firstNonZero++;
  }
  if (intEnd - firstNonZero > precision - scale) {
    return undefined;
  }
  const intDigits: string = firstNonZero === intEnd ? '0' : text.slice(firstNonZero, intEnd);
  const fracDigits: string = fracEnd === fracStart ? '' : text.slice(fracStart, fracEnd);
  const scaled: bigint = BigInt(intDigits + fracDigits) * 10n ** BigInt(scale - fracDigits.length);
  return negative ? -scaled : scaled;
}

/**
 * Creates the codec of a `fixed<P, S>` with the `precision` and the `scale`.
 *
 * - It is an `i64` when the `precision` is at most 18, and an `i128` when it is more.
 * - The scaled integer has at most `P` digits, so bytes of more fail with `InvalidFixed`.
 * - Its JSON is its text, and text with fewer digits after the point and an integer number are read too.
 * - A JSON number with a fraction isn't read, since it would be rounded.
 */
export function fixed(precision: number, scale: number): Fixed {
  const max: bigint = 10n ** BigInt(precision) - 1n;
  const name: string = `a fixed<${precision}, ${scale}>`;
  const isI64: boolean = precision <= 18;
  const checkScaled = (value: bigint): bigint => {
    if (typeof value !== 'bigint' || value > max || value < -max) {
      throw invalidValue(`${name} as a bigint of at most ${precision} digits`);
    }
    return value;
  };
  const read = (r: Reader, start: number): bigint => {
    const value: bigint = isI64 ? r.i64(start) : r.i128(start);
    if (value > max || value < -max) {
      throw invalid('InvalidFixed');
    }
    return value;
  };
  const text = (value: bigint): string => fixedText(checkScaled(value), scale);
  const parse = (text: string): bigint | undefined => {
    const value: bigint | undefined = parseFixed(text, precision, scale);
    return value !== undefined && value <= max && value >= -max ? value : undefined;
  };
  const fromText = (text: string): bigint => {
    const value: bigint | undefined = parse(text);
    if (value === undefined) {
      throw invalidJson(`expected ${name}, got ${stringJson(text)}`);
    }
    return value;
  };
  return {
    size: isI64 ? 8 : 16,
    precision,
    scale,
    key: { text, parse: fromText },
    text,
    parse,
    toNumber: (value: bigint): number => Number(text(value)),
    write: (w: Writer, value: bigint): void => (isI64 ? w.i64(checkScaled(value)) : w.i128(checkScaled(value))),
    read,
    check: (r: Reader, start: number): void => void read(r, start),
    view: read,
    compare: compareBigints,
    toJson: (value: bigint): string => '"' + text(value) + '"',
    readJson: (json: Json): bigint => {
      if (typeof json === 'string') {
        return fromText(json);
      }
      if (!(json instanceof JsonNumber)) {
        throw invalidJson(`expected ${name} as text or a number, got ${jsonType(json)}`);
      }
      const value: bigint | undefined = jsonInteger(json);
      if (value === undefined) {
        throw invalidJson(`expected ${name}, got a float`);
      }
      return fromText(String(value));
    },
  };
}

/** The codec of a probability, which is a number from 0 to 1 that is stored as its nearest `bits / max`. */
export interface Probability extends Codec<number, number> {
  /** The largest bits, which are the probability 1. */
  readonly max: number;

  /** Gets the probability of the `bits`, which is `bits / max`. */
  fromBits(bits: number): number;

  /** Gets the bits of the probability nearest to the `value`, which is from 0 to 1. */
  toBits(value: number): number;

  /**
   * Gets the probability nearest to the `value`, which is the number it is written as.
   *
   * - The `value` is clamped to 0 and 1, and NaN is 0.
   */
  nearest(value: number): number;
}

/**
 * Creates the codec of a probability of the `max` bits, whose values are `bits / max`.
 *
 * - A value is a number from 0 to 1, and it is written as the nearest probability, which reads back exactly.
 * - Its JSON is the number, and a JSON number from 0 to 1 is read as the nearest probability.
 */
function probability(
  name: string,
  size: number,
  max: number,
  write: (w: Writer, value: number) => void,
  read: (r: Reader, offset: number) => number,
): Probability {
  const toBits = (value: number): number => probabilityBits(value, max, name);
  const nearest = (value: number): number => Math.round((value > 0 ? Math.min(value, 1) : 0) * max) / max;
  return {
    size,
    max,
    fromBits: (bits: number): number => {
      if (!Number.isInteger(bits) || bits < 0 || bits > max) {
        throw invalidValue(`the bits of ${name}`);
      }
      return bits / max;
    },
    toBits,
    nearest,
    write: (w: Writer, value: number): void => write(w, value),
    read: (r: Reader, start: number): number => read(r, start),
    check: (): void => {},
    view: (r: Reader, start: number): number => read(r, start),
    compare: (a: number, b: number): number => compareNumbers(toBits(a), toBits(b)),
    toJson: (value: number): string => f64Text(toBits(value) / max),
    readJson: (json: Json): number => {
      if (!(json instanceof JsonNumber)) {
        throw invalidJson(`expected ${name} from 0 to 1, got ${jsonType(json)}`);
      }
      const integer: bigint | undefined = jsonInteger(json);
      const value: number = integer === undefined ? Number(json.text) : integer <= 1n ? Number(integer) : NaN;
      if (!(value >= 0 && value <= 1)) {
        throw invalidJson(`expected ${name} from 0 to 1, got ${json.text}`);
      }
      return nearest(value);
    },
  };
}

/** The codec of a `p8`, which is a number from 0 to 1 stored as `bits / 255`. */
export const p8: Probability = probability(
  'a p8',
  1,
  0xff,
  (w: Writer, value: number): void => w.p8(value),
  (r: Reader, offset: number): number => r.p8(offset),
);

/** The codec of a `p16`, which is a number from 0 to 1 stored as `bits / 65,535`. */
export const p16: Probability = probability(
  'a p16',
  2,
  0xffff,
  (w: Writer, value: number): void => w.p16(value),
  (r: Reader, offset: number): number => r.p16(offset),
);

/** The codec of a `p32`, which is a number from 0 to 1 stored as `bits / 4,294,967,295`. */
export const p32: Probability = probability(
  'a p32',
  4,
  0xffff_ffff,
  (w: Writer, value: number): void => w.p32(value),
  (r: Reader, offset: number): number => r.p32(offset),
);

/**
 * The most digits of a `bigint` in JSON.
 *
 * - A longer one takes so long to convert that it blocks a server.
 */
const MAX_BIGINT_DIGITS: number = 4300;

/** The first integer with more than `MAX_BIGINT_DIGITS` digits. */
const BIGINT_LIMIT: bigint = 10n ** BigInt(MAX_BIGINT_DIGITS);

/** Checks the `value` is a `bigint`, and gets it. */
function checkBigint(value: bigint): bigint {
  if (typeof value !== 'bigint') {
    throw invalidValue('a bigint');
  }
  return value;
}

/** Gets the decimal text of the `value`, which has at most `MAX_BIGINT_DIGITS` digits. */
function bigintText(value: bigint): string {
  if ((checkBigint(value) < 0n ? -value : value) >= BIGINT_LIMIT) {
    throw invalid('TooLarge');
  }
  return String(value);
}

/**
 * Parses the decimal `text` of an integer, which is an optional `-` and digits. (ex: `-123`)
 *
 * - It has at most `MAX_BIGINT_DIGITS` digits after its leading zeros.
 */
function parseBigint(text: string): bigint {
  const negative: boolean = text.charCodeAt(0) === 0x2d;
  const start: number = negative ? 1 : 0;
  if (start === text.length) {
    throw invalidJson(`expected a bigint as text, got ${stringJson(text)}`);
  }
  for (let index: number = start; index < text.length; index++) {
    const code: number = text.charCodeAt(index);
    if (code < 0x30 || code > 0x39) {
      throw invalidJson(`expected a bigint as text, got ${stringJson(text)}`);
    }
  }
  let firstNonZero: number = start;
  while (firstNonZero < text.length && text.charCodeAt(firstNonZero) === 0x30) {
    firstNonZero++;
  }
  if (firstNonZero === text.length) {
    return 0n;
  }
  if (text.length - firstNonZero > MAX_BIGINT_DIGITS) {
    throw invalidJson(`expected a bigint of at most ${MAX_BIGINT_DIGITS} digits`);
  }
  const digits: string = firstNonZero === start ? text : (negative ? '-' : '') + text.slice(firstNonZero);
  return BigInt(digits);
}

/**
 * Gets the encoding of the `value`: its fewest little-endian two's complement bytes.
 *
 * - 0 has no bytes.
 */
export function bigintBytes(value: bigint): Uint8Array {
  if (value === 0n) {
    return new Uint8Array(0);
  }
  const len: number = Math.floor((value < 0n ? ~value : value).toString(2).length / 8) + 1;
  const hex: string = BigInt.asUintN(len * 8, value)
    .toString(16)
    .padStart(len * 2, '0');
  const bytes: Uint8Array = new Uint8Array(len);
  for (let index: number = 0; index < len; index++) {
    bytes[index] = parseInt(hex.slice(hex.length - 2 * index - 2, hex.length - 2 * index), 16);
  }
  return bytes;
}

/** Checks the bytes of a `bigint` from `start` to `end` use the minimal two's complement form. */
function checkBigintBytes(bytes: Uint8Array, start: number, end: number): void {
  const len: number = end - start;
  if (len === 0) {
    return;
  }
  const last: number = bytes[end - 1]!;
  const before: number = len === 1 ? 0 : bytes[end - 2]! & 0x80;
  if ((last === 0 && (len === 1 || before === 0)) || (last === 0xff && len > 1 && before !== 0)) {
    throw invalid('InvalidBigInt');
  }
}

/**
 * Reads the `bigint` of the bytes from the `start` to the `end`.
 *
 * - The bytes must be the fewest bytes of their integer, so a last sign byte that isn't needed fails.
 */
function readBigint(bytes: Uint8Array, start: number, end: number): bigint {
  const len: number = end - start;
  if (len === 0) {
    return 0n;
  }
  checkBigintBytes(bytes, start, end);
  let hex: string = '';
  for (let index: number = end - 1; index >= start; index--) {
    hex += bytes[index]!.toString(16).padStart(2, '0');
  }
  return BigInt.asIntN(len * 8, BigInt('0x' + hex));
}

/**
 * The codec of a `bigint`, which is a signed integer of any size.
 *
 * - It is its fewest little-endian two's complement bytes, and is variable-size like a string.
 * - Its JSON is its decimal text of at most 4,300 digits, and an integer number is read too.
 * - It is the key of a JSON object as its text.
 */
export const bigint: Codec<bigint, bigint> = {
  size: -1,
  key: { text: bigintText, parse: parseBigint },
  write: (w: Writer, value: bigint): void => w.raw(bigintBytes(checkBigint(value))),
  read: (r: Reader, start: number, end: number): bigint => readBigint(r.bytes, start, end),
  check: (r: Reader, start: number, end: number): void => checkBigintBytes(r.bytes, start, end),
  view: (r: Reader, start: number, end: number): bigint => readBigint(r.bytes, start, end),
  compare: compareBigints,
  toJson: (value: bigint): string => '"' + bigintText(value) + '"',
  readJson: (json: Json): bigint => {
    if (typeof json === 'string') {
      return parseBigint(json);
    }
    if (!(json instanceof JsonNumber)) {
      throw invalidJson(`expected a bigint as text or a number, got ${jsonType(json)}`);
    }
    const value: bigint | undefined = jsonInteger(json);
    if (value === undefined) {
      throw invalidJson(`expected a bigint, got ${json.text}`);
    }
    return value;
  },
};
