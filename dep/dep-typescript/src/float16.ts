/**
 * The `f16` values, which are numbers rounded to the nearest `f16`.
 *
 * - The math is done on `f64` numbers, & no `Math.f16round` is needed.
 * - The text of an `f16` is the shortest number that is read back as it.
 *
 * @module
 */

import { f64Text } from './floats.ts';

/** The bits of the one NaN. */
export const F16_NAN_BITS: number = 0x7e00;

/** The bits of the exponent, which are all set in an infinity & a NaN. */
const EXP_MASK: number = 0x7c00;

/** The smallest normal `f16`. (`2^-14`) */
const MIN_NORMAL: number = 2 ** -14;

/** The bytes of an `f64`, to read its exponent. */
const F64_VIEW: DataView = new DataView(new ArrayBuffer(8));

/** Rounds the non-negative `value` to an integer, with a tie going to the even one. */
function roundEven(value: number): number {
  const floor: number = Math.floor(value);
  const rest: number = value - floor;
  if (rest > 0.5 || (rest === 0.5 && floor % 2 === 1)) {
    return floor + 1;
  }
  return floor;
}

/**
 * Gets the bits of the `f16` nearest to the `value`, with a tie going to the even one.
 *
 * - A value past the largest `f16` is infinite, & any NaN is the one NaN.
 * - `-0` & a negative value that rounds to 0 are `0`.
 */
export function f16Bits(value: number): number {
  if (value !== value) {
    return F16_NAN_BITS;
  }
  const sign: number = value < 0 ? 0x8000 : 0;
  const magnitude: number = Math.abs(value);
  let bits: number;
  if (magnitude < MIN_NORMAL) {
    bits = roundEven(magnitude * 2 ** 24);
  } else {
    F64_VIEW.setFloat64(0, magnitude);
    const exp: number = (F64_VIEW.getUint16(0) >>> 4) - 1023;
    bits = exp > 15 ? EXP_MASK : ((exp + 14) << 10) + roundEven(magnitude * 2 ** (10 - exp));
  }
  return bits === 0 ? 0 : sign | Math.min(bits, EXP_MASK);
}

/** Gets the `f16` of the `bits` as a number, which is exact. */
export function f16FromBits(bits: number): number {
  const exp: number = (bits & EXP_MASK) >> 10;
  const fraction: number = bits & 0x3ff;
  let magnitude: number;
  if (exp === 0x1f) {
    magnitude = fraction === 0 ? Infinity : NaN;
  } else if (exp === 0) {
    magnitude = fraction * 2 ** -24;
  } else {
    magnitude = (fraction + 0x400) * 2 ** (exp - 25);
  }
  return (bits & 0x8000) === 0 ? magnitude : -magnitude;
}

/** Checks if the `bits` are an `f16`, which `-0` & any NaN but the one NaN are not. */
export function isF16Bits(bits: number): boolean {
  if ((bits & 0x7fff) > EXP_MASK) {
    return bits === F16_NAN_BITS;
  }
  return bits !== 0x8000;
}

/** Rounds the `value` to the nearest `f16`, with a tie going to the even one. */
export function f16Round(value: number): number {
  return f16FromBits(f16Bits(value));
}

/**
 * Gets the shortest number that is read back as the same `f16` as the `value`. (ex: `0.1`)
 *
 * - It is the value of the shortest decimal of the `f16`, rounded with ties to even.
 */
export function f16Shortest(value: number): number {
  const bits: number = f16Bits(value);
  const exact: number = f16FromBits(bits);
  if (exact === 0 || exact !== exact || exact === Infinity || exact === -Infinity) {
    return exact;
  }
  const [digits, exponent]: [string, number] = exactDigits(Math.abs(exact));
  for (let len: number = 1; len < digits.length; len++) {
    const [rounded, roundedExponent]: [string, number] = roundDigits(digits, exponent, len);
    const shortest: number = Number(rounded + 'e' + roundedExponent);
    if (f16Bits(exact < 0 ? -shortest : shortest) === bits) {
      return exact < 0 ? -shortest : shortest;
    }
  }
  return exact;
}

/**
 * Gets the JSON text of the finite `value` of an `f16`. (ex: `0.1`, `65500.0` or `6e-8`)
 *
 * - It is the text of its shortest number, laid out like the text of an `f64`.
 */
export function f16Text(value: number): string {
  return f64Text(f16Shortest(value));
}

/**
 * Gets every digit of the positive `value` of an `f16` & the exponent of the last one.
 *
 * - The `value` is an integer times a power of 2, so its decimal has an end.
 */
function exactDigits(value: number): [string, number] {
  let power: number = 0;
  let integer: number = value;
  while (!Number.isInteger(integer)) {
    integer *= 2;
    power++;
  }
  const digits: bigint = BigInt(integer) * 5n ** BigInt(power);
  return [String(digits), -power];
}

/**
 * Rounds the `digits` times `10^exponent` to the `len` digits, with a tie going to the even ones.
 *
 * - The result is the digits & the exponent of the last one.
 */
function roundDigits(digits: string, exponent: number, len: number): [string, number] {
  const cut: number = digits.length - len;
  const kept: bigint = BigInt(digits.slice(0, len));
  const rest: string = digits.slice(len);
  const half: string = '5'.padEnd(cut, '0');
  const isUp: boolean = rest > half || (rest === half && kept % 2n === 1n);
  return [String(isUp ? kept + 1n : kept), exponent + cut];
}
