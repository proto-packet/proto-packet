/**
 * The `f128` values, which JavaScript has no type of, so each is kept as its bits.
 *
 * - The text of a float is its shortest decimal that is read back as the float.
 * - The math of the text is exact, with `bigint` values, so it is slow but never wrong.
 *
 * @module
 */

import { layout } from './floats.ts';

/** The number of fraction bits. */
const FRACTION_BITS: bigint = 112n;

/** The exponent bias. */
const BIAS: number = 16_383;

/** The exponent of the lowest bit of a subnormal float. (`2^-16494`) */
const MIN_BIT_EXP: number = 1 - BIAS - 112;

/** The sign bit. */
const SIGN_BIT: bigint = 1n << 127n;

/** The bits of the exponent, which are all set in an infinity & a NaN. */
const EXP_MASK: bigint = 0x7fffn << FRACTION_BITS;

/** The bits of the fraction, below the exponent. */
const FRACTION_MASK: bigint = (1n << FRACTION_BITS) - 1n;

/** The bits of the one NaN. */
const NAN_BITS: bigint = 0x7fff8n << 108n;

/** The most significant digits any float needs to be read back as itself. */
const MAX_DIGITS: number = 36;

/** The largest exponent of the first digit of a finite float. */
const MAX_SCI_EXP: number = 4932;

/** The exponent of the first digit below which a float is 0. (half of `2^-16494` is `3e-4966`) */
const MIN_SCI_EXP: number = -4967;

/** The most significant digits of a parsed number, since its math is slow for more. */
const MAX_PARSED_DIGITS: number = 1000;

/** The largest exponent of a parsed number, which any larger one is clamped to. */
const MAX_PARSED_EXP: number = 1_000_000;

/** The bytes of an `f64`, split into its parts. */
const F64_VIEW: DataView = new DataView(new ArrayBuffer(8));

/**
 * A 128-bit float, kept as its IEEE 754 bits.
 *
 * - `-0` is `0`, & any NaN is the one NaN.
 * - It is ordered by number, with the NaN last.
 * - It is the native value of an `f128`, & `bits` is its only property.
 */
export class Float128 {
  /** The one NaN. */
  static readonly NAN: Float128 = new Float128(NAN_BITS);

  /** Positive infinity. */
  static readonly INFINITY: Float128 = new Float128(EXP_MASK);

  /** Negative infinity. */
  static readonly NEG_INFINITY: Float128 = new Float128(EXP_MASK | SIGN_BIT);

  /** The bits, as an unsigned integer of 128 bits. */
  readonly bits: bigint;

  /** Creates a new float with the `bits`, which are checked. */
  private constructor(bits: bigint) {
    this.bits = bits;
  }

  /**
   * Creates the float with the `bits`.
   *
   * - Returns `undefined` when the `bits` aren't 128 bits, or are `-0` or a NaN that isn't the one NaN.
   */
  static fromBits(bits: bigint): Float128 | undefined {
    return Float128.isValidBits(bits) ? new Float128(bits) : undefined;
  }

  /** Creates the float with the `bits` of 128 bits, as `0` if they are `-0` & the one NaN if they are any NaN. */
  static fromBitsNormalized(bits: bigint): Float128 {
    if (isNanBits(bits)) {
      return Float128.NAN;
    }
    return new Float128(bits === SIGN_BIT ? 0n : bits);
  }

  /** Checks if the `bits` are a float, which `-0` & any NaN but the one NaN are not. */
  static isValidBits(bits: bigint): boolean {
    if (typeof bits !== 'bigint' || BigInt.asUintN(128, bits) !== bits) {
      return false;
    }
    return isNanBits(bits) ? bits === NAN_BITS : bits !== SIGN_BIT;
  }

  /** Creates the float of the `value`, which is exact. */
  static fromNumber(value: number): Float128 {
    F64_VIEW.setFloat64(0, value);
    const bits: bigint = F64_VIEW.getBigUint64(0);
    const sign: bigint = (bits >> 63n) << 127n;
    const exp: number = Number((bits >> 52n) & 0x7ffn);
    const fraction: bigint = bits & ((1n << 52n) - 1n);
    let magnitude: bigint;
    if (exp === 0x7ff) {
      magnitude = EXP_MASK | fraction;
    } else if (exp === 0) {
      if (fraction === 0n) {
        magnitude = 0n;
      } else {
        const top: number = bitLength(fraction) - 1;
        const biased: bigint = BigInt(top - 1074 + BIAS);
        magnitude = (biased << FRACTION_BITS) | ((fraction << BigInt(112 - top)) & FRACTION_MASK);
      }
    } else {
      magnitude = (BigInt(exp - 1023 + BIAS) << FRACTION_BITS) | (fraction << 60n);
    }
    return Float128.fromBitsNormalized(sign | magnitude);
  }

  /**
   * Parses the `text` of a float.
   *
   * - The text is a decimal number, `NaN`, `Infinity` or `-Infinity`. (ex: `-1.25e-3`)
   * - The float is the nearest to the number, with a tie going to the even one.
   * - A number past the largest float is infinite.
   * - Returns `undefined` for other text, & for a number of more than 1,000 significant digits.
   */
  static parse(text: string): Float128 | undefined {
    if (text === 'NaN') {
      return Float128.NAN;
    }
    if (text === 'Infinity') {
      return Float128.INFINITY;
    }
    if (text === '-Infinity') {
      return Float128.NEG_INFINITY;
    }
    const decimal: Decimal | undefined = parseDecimal(text);
    return decimal === undefined ? undefined : fromDecimal(decimal);
  }

  /** Checks if the float is the NaN. */
  isNaN(): boolean {
    return this.bits === NAN_BITS;
  }

  /** Checks if the float is neither infinite nor the NaN. */
  isFinite(): boolean {
    return (this.bits & EXP_MASK) !== EXP_MASK;
  }

  /** Checks if the float is less than 0. */
  isNegative(): boolean {
    return (this.bits & SIGN_BIT) !== 0n;
  }

  /** Compares the float with the `other`, by number with the NaN last. */
  compare(other: Float128): number {
    const a: bigint = orderKey(this.bits);
    const b: bigint = orderKey(other.bits);
    return a < b ? -1 : a > b ? 1 : 0;
  }

  /** Checks if the float is the `other`, by its bits. */
  equals(other: Float128): boolean {
    return this.bits === other.bits;
  }

  /**
   * Gets the number nearest to the float, with a tie going to the even one.
   *
   * - A float past the largest `f64` is infinite.
   */
  toNumber(): number {
    const parts: [bigint, number] | undefined = this.parts();
    let magnitude: number;
    if (parts === undefined) {
      magnitude = this.isNaN() ? NaN : Infinity;
    } else {
      magnitude = roundToNumber(parts[0], parts[1]);
    }
    return this.isNegative() ? -magnitude : magnitude;
  }

  /**
   * Gets the text of the float. (ex: `0.1` or `1.5e+300`)
   *
   * - A finite float is its shortest decimal, laid out like the text of an `f64` in JSON.
   * - The NaN is `NaN`, & the infinities are `Infinity` & `-Infinity`.
   */
  toString(): string {
    const parts: [bigint, number] | undefined = this.parts();
    if (parts === undefined) {
      return this.isNaN() ? 'NaN' : this.isNegative() ? '-Infinity' : 'Infinity';
    }
    const [digits, exp]: [string, number] = this.shortest(parts[0], parts[1]);
    if (digits.length === 0) {
      return '0.0';
    }
    return layout(this.isNegative(), digits, exp + digits.length - 1, -5, 15);
  }

  /** Gets the integer significand & the exponent of its lowest bit, if the float is finite. */
  private parts(): [bigint, number] | undefined {
    if (!this.isFinite()) {
      return undefined;
    }
    const exp: number = Number((this.bits & EXP_MASK) >> FRACTION_BITS);
    const fraction: bigint = this.bits & FRACTION_MASK;
    if (exp === 0) {
      return [fraction, MIN_BIT_EXP];
    }
    return [fraction | (1n << FRACTION_BITS), exp - 1 + MIN_BIT_EXP];
  }

  /**
   * Gets the shortest decimal of `significand * 2^bitExp`, which is read back as the float.
   *
   * - The result is the digits, with no zeros at either end, & the exponent of the last one.
   */
  private shortest(significand: bigint, bitExp: number): [string, number] {
    if (significand === 0n) {
      return ['', 0];
    }
    const top: number = bitLength(significand) - 1 + bitExp;
    const sciExp: { value: number } = { value: Math.floor(top * Math.log10(2)) };
    let decimal: Decimal = { negative: false, digits: '', exp: 0 };
    for (let len: number = 1; len <= MAX_DIGITS; len++) {
      const [digits, exp]: [bigint, number] = roundToDigits(significand, bitExp, len, sciExp);
      decimal = newDecimal(this.isNegative(), String(digits), exp);
      if (fromDecimal(decimal).bits === this.bits) {
        break;
      }
    }
    return [decimal.digits, decimal.exp];
  }
}

/** Checks if the `bits` are any NaN. */
function isNanBits(bits: bigint): boolean {
  return (bits & ~SIGN_BIT) > EXP_MASK;
}

/** Gets the key of the `bits` whose order is the order of their floats, with the NaN last. */
function orderKey(bits: bigint): bigint {
  return (bits & SIGN_BIT) !== 0n ? BigInt.asUintN(128, ~bits) : bits | SIGN_BIT;
}

/** Gets the number of bits of the positive `value`. */
function bitLength(value: bigint): number {
  return value.toString(2).length;
}

/**
 * Gets the number nearest to `significand * 2^bitExp`, with a tie going to the even one.
 *
 * - A number past the largest `f64` is infinite.
 */
function roundToNumber(significand: bigint, bitExp: number): number {
  if (significand === 0n) {
    return 0;
  }
  const exp: number = bitLength(significand) - 1 + bitExp;
  if (exp > 1023) {
    return Infinity;
  }
  const lowExp: number = Math.max(exp - 52, -1074);
  const shift: number = lowExp - bitExp;
  if (shift <= 0) {
    return Number(significand << BigInt(-shift)) * 2 ** lowExp;
  }
  const quotient: bigint = significand >> BigInt(shift);
  const rest: bigint = significand - (quotient << BigInt(shift));
  const half: bigint = 1n << BigInt(shift - 1);
  const isUp: boolean = rest > half || (rest === half && (quotient & 1n) === 1n);
  return Number(isUp ? quotient + 1n : quotient) * 2 ** lowExp;
}

/**
 * Rounds `significand * 2^bitExp` to the `len` digits, with a tie going to the even ones.
 *
 * - The `sciExp` is a guess of the exponent of the first digit, which is fixed in place.
 * - The result is the digits & the exponent of the last one.
 */
function roundToDigits(significand: bigint, bitExp: number, len: number, sciExp: { value: number }): [bigint, number] {
  const min: bigint = 10n ** BigInt(len - 1);
  const max: bigint = 10n ** BigInt(len);
  for (;;) {
    const exp: number = sciExp.value - len + 1;
    const [num, den]: [bigint, bigint] = scaled(significand, bitExp, -exp);
    const digits: bigint = num / den;
    if (digits >= max) {
      sciExp.value++;
    } else if (digits < min) {
      sciExp.value--;
    } else {
      const rounded: bigint = isRoundUp(num - digits * den, den, digits) ? digits + 1n : digits;
      if (rounded === max) {
        sciExp.value++;
        return [min, exp + 1];
      }
      return [rounded, exp];
    }
  }
}

/** Gets `significand * 2^bitExp * 10^scale` as a numerator & a denominator. */
function scaled(significand: bigint, bitExp: number, scale: number): [bigint, bigint] {
  let num: bigint = significand;
  let den: bigint = 1n;
  if (bitExp >= 0) {
    num <<= BigInt(bitExp);
  } else {
    den <<= BigInt(-bitExp);
  }
  if (scale >= 0) {
    num *= 10n ** BigInt(scale);
  } else {
    den *= 10n ** BigInt(-scale);
  }
  return [num, den];
}

/** Checks if the `quotient` with the remainder `rest` of a division by `den` rounds up, with a tie to even. */
function isRoundUp(rest: bigint, den: bigint, quotient: bigint): boolean {
  const twice: bigint = rest * 2n;
  return twice > den || (twice === den && (quotient & 1n) === 1n);
}

/** A decimal number, which is its `digits` times `10^exp`, with no zeros at either end of its digits. */
interface Decimal {
  /** Whether the number is negative. */
  readonly negative: boolean;

  /** The digits, which are empty for 0. */
  readonly digits: string;

  /** The exponent of `10` that the digits are multiplied by. */
  readonly exp: number;
}

/** Creates the decimal of the `digits` times `10^exp`, without the zeros at either end of them. */
function newDecimal(negative: boolean, digits: string, exp: number): Decimal {
  const trimmed: string = digits.replace(/^0+/, '');
  const significant: string = trimmed.replace(/0+$/, '');
  return { negative, digits: significant, exp: exp + trimmed.length - significant.length };
}

/**
 * Parses the `text` of a decimal number. (ex: `-1.25e-3`)
 *
 * - The text is an optional `-`, digits, an optional `.` & digits, & an optional exponent.
 * - The exponent is an `e` or an `E`, an optional sign & digits, & one past 1,000,000 is clamped to it.
 * - Text with more than 1,000 significant digits isn't a decimal.
 */
function parseDecimal(text: string): Decimal | undefined {
  const match: RegExpExecArray | null = /^(-?)([0-9]+)(?:\.([0-9]+))?(?:[eE]([+-]?)([0-9]+))?$/.exec(text);
  if (match === null) {
    return undefined;
  }
  const [, sign, integer, fraction = '', expSign, expDigits = '0'] = match;
  const digits: string = expDigits.replace(/^0+/, '');
  const exp: number = digits.length > 7 ? MAX_PARSED_EXP : Math.min(Number(digits), MAX_PARSED_EXP);
  const decimal: Decimal = newDecimal(
    sign === '-',
    integer! + fraction,
    (expSign === '-' ? -exp : exp) - fraction.length,
  );
  return decimal.digits.length <= MAX_PARSED_DIGITS ? decimal : undefined;
}

/** Gets the float nearest to the `decimal`, with a tie going to the even one. */
function fromDecimal(decimal: Decimal): Float128 {
  const sign: bigint = decimal.negative ? SIGN_BIT : 0n;
  const sciExp: number = decimal.exp + decimal.digits.length - 1;
  let magnitude: bigint;
  if (decimal.digits.length === 0 || sciExp < MIN_SCI_EXP) {
    magnitude = 0n;
  } else if (sciExp > MAX_SCI_EXP) {
    magnitude = EXP_MASK;
  } else {
    magnitude = nearestMagnitude(decimal);
  }
  return Float128.fromBitsNormalized(sign | magnitude);
}

/** Gets the bits of the magnitude nearest to the `decimal`, which is in the range of a float. */
function nearestMagnitude(decimal: Decimal): bigint {
  let num: bigint = BigInt(decimal.digits);
  let den: bigint = 1n;
  if (decimal.exp >= 0) {
    num *= 10n ** BigInt(decimal.exp);
  } else {
    den *= 10n ** BigInt(-decimal.exp);
  }
  let bitExp: number = bitLength(num) - bitLength(den) - 112;
  for (;;) {
    bitExp = Math.max(bitExp, MIN_BIT_EXP);
    const n: bigint = bitExp >= 0 ? num : num << BigInt(-bitExp);
    const d: bigint = bitExp >= 0 ? den << BigInt(bitExp) : den;
    const quotient: bigint = n / d;
    if (quotient >> 113n !== 0n) {
      bitExp++;
    } else if (quotient >> FRACTION_BITS === 0n && bitExp > MIN_BIT_EXP) {
      bitExp--;
    } else {
      const rounded: bigint = isRoundUp(n - quotient * d, d, quotient) ? quotient + 1n : quotient;
      return magnitudeBits(rounded, bitExp);
    }
  }
}

/**
 * Gets the bits of the magnitude `significand * 2^bitExp`.
 *
 * - The `significand` is less than `2^113`, or is `2^113` from rounding up.
 * - A normal `significand` has its 113th bit, which adds 1 to the exponent bits.
 */
function magnitudeBits(significand: bigint, bitExp: number): bigint {
  const exp: number = significand >> FRACTION_BITS !== 0n ? bitExp - MIN_BIT_EXP : 0;
  const bits: bigint = (BigInt(exp) << FRACTION_BITS) + significand;
  return bits < EXP_MASK ? bits : EXP_MASK;
}
