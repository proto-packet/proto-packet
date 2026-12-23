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

/** The bits of the exponent, which are all set in an infinity and a NaN. */
const EXP_MASK: bigint = 0x7fffn << FRACTION_BITS;

/** The bits of the fraction, below the exponent. */
const FRACTION_MASK: bigint = (1n << FRACTION_BITS) - 1n;

/** The bits of the one NaN. */
const NAN_BITS: bigint = 0x7fff8n << 108n;

/** The largest exponent of the first digit of a finite float. */
const MAX_SCI_EXP: number = 4932;

/** The exponent of the first digit below which a float is 0. (half of `2^-16494` is `3e-4966`) */
const MIN_SCI_EXP: number = -4967;

/** The maximum significant digits retained before folding remaining digits into a sticky 1. */
const MAX_PARSED_DIGITS: number = 11_600;

/** The largest net exponent of a parsed number, which any larger one is clamped to. */
const MAX_PARSED_EXP: number = 1_000_000;

/** The bound on the raw parsed exponent before adding the decimal-point shift. */
const MAX_RAW_EXP: number = 1_000_000_000_000;

/** The leading significand bit of a normal float. */
const NORMAL_BIT: bigint = 1n << FRACTION_BITS;

/** The bytes of an `f64`, split into its parts. */
const F64_VIEW: DataView = new DataView(new ArrayBuffer(8));

/**
 * A 128-bit float, kept as its IEEE 754 bits.
 *
 * - `-0` is `0`, and any NaN is the one NaN.
 * - It is ordered by number, with the NaN last.
 * - It is the native value of an `f128`, and `bits` is its only property.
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

  /** Creates the float with the `bits` of 128 bits, as `0` if they are `-0` and the one NaN if they are any NaN. */
  static fromBitsNormalized(bits: bigint): Float128 {
    if (isNanBits(bits)) {
      return Float128.NAN;
    }
    return new Float128(bits === SIGN_BIT ? 0n : bits);
  }

  /** Checks if the `bits` are a float, which `-0` and any NaN but the one NaN are not. */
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
   * - Trailing digits past full precision fold into a sticky digit.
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
   * - The NaN is `NaN`, and the infinities are `Infinity` and `-Infinity`.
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

  /** Gets the integer significand and the exponent of its lowest bit, if the float is finite. */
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
   * - Uses exact interval arithmetic so asymmetric powers of 2 stay minimal.
   * - The result is the digits, with no zeros at either end, and the exponent of the last one.
   */
  private shortest(significand: bigint, bitExp: number): [string, number] {
    if (significand === 0n) {
      return ['', 0];
    }
    const isEven: boolean = (significand & 1n) === 0n;
    const asymmetric: boolean = significand === NORMAL_BIT && bitExp > MIN_BIT_EXP;
    let valNum: bigint;
    let dLoNum: bigint;
    let dHiNum: bigint;
    let commonExp: number;
    if (asymmetric) {
      valNum = significand << 2n;
      dLoNum = 1n;
      dHiNum = 2n;
      commonExp = bitExp - 2;
    } else {
      valNum = significand << 1n;
      dLoNum = 1n;
      dHiNum = 1n;
      commonExp = bitExp - 1;
    }

    const hiNum: bigint = valNum + dHiNum;
    let k: number = Math.floor((bitLength(hiNum) - 1 + commonExp) * Math.LOG10E * Math.LN2);

    let rVal: bigint = valNum;
    let dLo: bigint = dLoNum;
    let dHi: bigint = dHiNum;
    let s: bigint = 1n;
    if (commonExp >= 0) {
      const shift: bigint = BigInt(commonExp);
      rVal <<= shift;
      dLo <<= shift;
      dHi <<= shift;
    } else {
      s <<= BigInt(-commonExp);
    }
    if (k >= 0) {
      s *= 10n ** BigInt(k);
    } else {
      const pow: bigint = 10n ** BigInt(-k);
      rVal *= pow;
      dLo *= pow;
      dHi *= pow;
    }

    for (;;) {
      const hi: bigint = rVal + dHi;
      const tenS: bigint = s * 10n;
      if (hi > tenS || (isEven && hi === tenS)) {
        s = tenS;
        k++;
      } else if (hi < s || (!isEven && hi === s)) {
        rVal *= 10n;
        dLo *= 10n;
        dHi *= 10n;
        k--;
      } else {
        break;
      }
    }

    let digits: string = '';
    for (;;) {
      const digit: number = Number(rVal / s);
      rVal %= s;
      const lowOk: boolean = isEven ? rVal <= dLo : rVal < dLo;
      const highOk: boolean = isEven ? rVal + dHi >= s : rVal + dHi > s;
      if (!lowOk && !highOk) {
        digits += String(digit);
        rVal *= 10n;
        dLo *= 10n;
        dHi *= 10n;
        k--;
      } else if (lowOk && !highOk) {
        digits += String(digit);
        break;
      } else if (!lowOk) {
        digits += String(digit + 1);
        break;
      } else {
        const doubled: bigint = rVal << 1n;
        const chosen: number = doubled < s ? digit : doubled > s ? digit + 1 : digit + (digit & 1);
        digits += String(chosen);
        break;
      }
    }
    const decimal: Decimal = newDecimal(this.isNegative(), digits, k);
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
  let start: number = 0;
  while (start < digits.length && digits.charCodeAt(start) === 0x30) {
    start++;
  }
  let end: number = digits.length;
  while (end > start && digits.charCodeAt(end - 1) === 0x30) {
    end--;
  }
  return { negative, digits: digits.slice(start, end), exp: exp + (digits.length - end) };
}

/**
 * Parses the `text` of a decimal number. (ex: `-1.25e-3`)
 *
 * - The text is an optional `-`, digits, an optional `.` and digits, and an optional exponent.
 * - Leading and trailing zeros are trimmed before allocating significant digits.
 * - Significant digits past 11,600 fold into a trailing sticky `1`.
 */
function parseDecimal(text: string): Decimal | undefined {
  let index: number = 0;
  const negative: boolean = text.charCodeAt(0) === 0x2d;
  if (negative) {
    index = 1;
  }
  const integerStart: number = index;
  index = skipDigits(text, index);
  if (index === integerStart) {
    return undefined;
  }
  const integerEnd: number = index;
  let fractionStart: number = index;
  let fractionEnd: number = index;
  if (index < text.length && text.charCodeAt(index) === 0x2e) {
    fractionStart = index + 1;
    index = skipDigits(text, fractionStart);
    if (index === fractionStart) {
      return undefined;
    }
    fractionEnd = index;
  }
  let rawExp: number = 0;
  if (index < text.length) {
    const e: number = text.charCodeAt(index);
    if (e !== 0x65 && e !== 0x45) {
      return undefined;
    }
    index++;
    let isExpNegative: boolean = false;
    if (index < text.length) {
      const signChar: number = text.charCodeAt(index);
      if (signChar === 0x2d || signChar === 0x2b) {
        isExpNegative = signChar === 0x2d;
        index++;
      }
    }
    const expStart: number = index;
    index = skipDigits(text, expStart);
    if (index === expStart || index !== text.length) {
      return undefined;
    }
    for (let at: number = expStart; at < index; at++) {
      rawExp = Math.min(rawExp * 10 + (text.charCodeAt(at) - 0x30), MAX_RAW_EXP);
    }
    if (isExpNegative) {
      rawExp = -rawExp;
    }
  }

  let intStart: number = integerStart;
  while (intStart < integerEnd && text.charCodeAt(intStart) === 0x30) {
    intStart++;
  }
  let fracEnd: number = fractionEnd;
  while (fracEnd > fractionStart && text.charCodeAt(fracEnd - 1) === 0x30) {
    fracEnd--;
  }

  let headStart: number;
  let headEnd: number;
  let tailStart: number;
  let tailEnd: number;
  let shift: number;
  if (intStart < integerEnd) {
    if (fracEnd > fractionStart) {
      headStart = intStart;
      headEnd = integerEnd;
      tailStart = fractionStart;
      tailEnd = fracEnd;
      shift = -(fracEnd - fractionStart);
    } else {
      let intEnd: number = integerEnd;
      while (intEnd > intStart && text.charCodeAt(intEnd - 1) === 0x30) {
        intEnd--;
      }
      headStart = intStart;
      headEnd = intEnd;
      tailStart = 0;
      tailEnd = 0;
      shift = integerEnd - intEnd;
    }
  } else if (fracEnd > fractionStart) {
    let fracStart: number = fractionStart;
    while (fracStart < fracEnd && text.charCodeAt(fracStart) === 0x30) {
      fracStart++;
    }
    headStart = fracStart;
    headEnd = fracEnd;
    tailStart = 0;
    tailEnd = 0;
    shift = -(fracEnd - fractionStart);
  } else {
    return { negative, digits: '', exp: 0 };
  }

  const headLen: number = headEnd - headStart;
  const tailLen: number = tailEnd - tailStart;
  const totalLen: number = headLen + tailLen;
  let digits: string;
  let extraExp: number;
  if (totalLen <= MAX_PARSED_DIGITS) {
    digits =
      tailLen === 0 ? text.slice(headStart, headEnd) : text.slice(headStart, headEnd) + text.slice(tailStart, tailEnd);
    extraExp = 0;
  } else {
    const takeHead: number = Math.min(headLen, MAX_PARSED_DIGITS);
    const takeTail: number = MAX_PARSED_DIGITS - takeHead;
    digits = text.slice(headStart, headStart + takeHead) + text.slice(tailStart, tailStart + takeTail) + '1';
    extraExp = totalLen - (MAX_PARSED_DIGITS + 1);
  }
  const netExp: number = rawExp + shift + extraExp;
  const exp: number = Math.max(-MAX_PARSED_EXP, Math.min(MAX_PARSED_EXP, netExp));
  return { negative, digits, exp };
}

/** Skips ASCII digits in `text` starting at `index`. */
function skipDigits(text: string, index: number): number {
  let at: number = index;
  while (at < text.length) {
    const code: number = text.charCodeAt(at);
    if (code < 0x30 || code > 0x39) {
      break;
    }
    at++;
  }
  return at;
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
