/**
 * The `f16` values, which are numbers rounded to the nearest `f16`.
 *
 * - The math is done on `f64` numbers, and no `Math.f16round` is needed.
 * - The text of an `f16` is the shortest number that is read back as it.
 *
 * @module
 */

import { f64Text } from './floats.ts';

/** The bits of the one NaN. */
export const F16_NAN_BITS: number = 0x7e00;

/** The bits of the exponent, which are all set in an infinity and a NaN. */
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
 * - A value past the largest `f16` is infinite, and any NaN is the one NaN.
 * - `-0` and a negative value that rounds to 0 are `0`.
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

/** Checks if the `bits` are an `f16`, which `-0` and any NaN but the one NaN are not. */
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
 * - It uses the exact IEEE 754 rounding interval so asymmetric powers of 2 stay minimal.
 */
export function f16Shortest(value: number): number {
  const bits: number = f16Bits(value);
  const exact: number = f16FromBits(bits);
  if (exact === 0 || exact !== exact || exact === Infinity || exact === -Infinity) {
    return exact;
  }
  const magBits: number = bits & 0x7fff;
  const isEven: boolean = (magBits & 1) === 0;
  const expField: number = magBits >>> 10;
  const frac: number = magBits & 0x3ff;
  let sig: number;
  let bitExp: number;
  if (expField === 0) {
    sig = frac;
    bitExp = -24;
  } else {
    sig = frac | 0x400;
    bitExp = expField - 25;
  }
  const asymmetric: boolean = expField > 1 && frac === 0;
  let rVal: number;
  let dLo: number;
  let dHi: number;
  let commonExp: number;
  if (asymmetric) {
    rVal = sig * 4;
    dLo = 1;
    dHi = 2;
    commonExp = bitExp - 2;
  } else {
    rVal = sig * 2;
    dLo = 1;
    dHi = 1;
    commonExp = bitExp - 1;
  }

  let s: number = 1;
  if (commonExp >= 0) {
    const scale: number = 2 ** commonExp;
    rVal *= scale;
    dLo *= scale;
    dHi *= scale;
  } else {
    s = 2 ** -commonExp;
  }

  let k: number = 0;
  let hi: number = rVal + dHi;
  while (hi > 10 * s || (isEven && hi === 10 * s)) {
    s *= 10;
    k++;
  }
  while (hi < s || (!isEven && hi === s)) {
    rVal *= 10;
    dLo *= 10;
    dHi *= 10;
    hi = rVal + dHi;
    k--;
  }

  let digits: number = 0;
  for (;;) {
    const digit: number = Math.floor(rVal / s);
    rVal -= digit * s;
    const lowOk: boolean = isEven ? rVal <= dLo : rVal < dLo;
    const highOk: boolean = isEven ? rVal + dHi >= s : rVal + dHi > s;
    if (!lowOk && !highOk) {
      digits = digits * 10 + digit;
      rVal *= 10;
      dLo *= 10;
      dHi *= 10;
      k--;
    } else if (lowOk && !highOk) {
      digits = digits * 10 + digit;
      break;
    } else if (!lowOk) {
      digits = digits * 10 + digit + 1;
      break;
    } else {
      const doubled: number = rVal * 2;
      const chosen: number = doubled < s ? digit : doubled > s ? digit + 1 : digit + (digit & 1);
      digits = digits * 10 + chosen;
      break;
    }
  }
  const mag: number = k >= 0 ? digits * 10 ** k : digits / 10 ** -k;
  return (bits & 0x8000) !== 0 ? -mag : mag;
}

/**
 * Gets the JSON text of the finite `value` of an `f16`. (ex: `0.1`, `65500.0` or `6e-8`)
 *
 * - It is the text of its shortest number, laid out like the text of an `f64`.
 */
export function f16Text(value: number): string {
  return f64Text(f16Shortest(value));
}
