/**
 * The text of floats, as Rust's `serde_json` writes them.
 *
 * - A float is its shortest digits that read back to it.
 * - A tie between two digits goes to the even one.
 * - An `f32` is the shortest text of the `f32`, not of the `f64` that holds it.
 * - The text is fixed-point near 1, with `.0` on a whole number, and has an exponent outside that.
 *
 * @module
 */

/** The bits of an `f32`, shared by its views. */
const F32_BITS: Uint32Array = new Uint32Array(1);

/** The `f32` view of {@link F32_BITS}. */
const F32_VALUE: Float32Array = new Float32Array(F32_BITS.buffer);

/** The powers of ten whose product with an `f32` is exact in an `f64`. */
const F32_POWERS: readonly number[] = Array.from({ length: 12 }, (_: unknown, places: number): number => 10 ** places);

/**
 * Gets the JSON text of the finite `f64` `value`. (ex: `1.0`, `0.1` or `1e+16`)
 *
 * - The text is fixed-point when its exponent is from -5 to 15.
 */
export function f64Text(value: number): string {
  if (value === 0) {
    return '0.0';
  }
  const size: number = Math.abs(value);
  if (size >= 1e-5 && size < 1e16) {
    return Number.isInteger(value) ? value + '.0' : String(value);
  }
  const [digits, exponent]: [string, number] = splitDigits(String(value));
  return layout(value < 0, digits, exponent, -5, 15);
}

/**
 * Gets the JSON text of the finite `f32` `value`. (ex: `0.1`, not `0.10000000149011612`)
 *
 * - The text is fixed-point when its exponent is from -6 to 12.
 */
export function f32Text(value: number): string {
  if (value === 0) {
    return '0.0';
  }
  const size: number = Math.abs(value);
  if (size >= 1e-3 && size < 1e7) {
    return value < 0 ? '-' + f32Fixed(size) : f32Fixed(size);
  }
  const [digits, exponent]: [string, number] = f32Digits(size);
  return layout(value < 0, digits, exponent, -6, 12);
}

/**
 * Gets the text of the `f32` `value` from 0.001 to 10,000,000, with the fewest decimal places.
 *
 * - The decimals between the half-way points to the next `f32` values read back to the value.
 * - A half-way point has too many decimal places to be the text itself.
 * - The value and the half-way points times 10^11 have at most 52 bits, so they are exact.
 */
function f32Fixed(value: number): string {
  F32_VALUE[0] = value;
  const bits: number = F32_BITS[0]!;
  const half: number = 2 ** ((bits >>> 23) - 151);
  const low: number = value - ((bits & 0x7fffff) === 0 ? half / 2 : half);
  const high: number = value + half;
  for (let places: number = 0; places < F32_POWERS.length; places++) {
    const power: number = F32_POWERS[places]!;
    const decimal: number = roundToEven(value * power);
    if (decimal > low * power && decimal < high * power) {
      const digits: string = String(decimal).padStart(places + 1, '0');
      const point: number = digits.length - places;
      return digits.slice(0, point) + '.' + (places === 0 ? '0' : digits.slice(point));
    }
  }
  throw new Error('an f32 always has 9 digits that read back to it');
}

/** Rounds the positive `value` to the nearest integer, and a tie to the even one. */
function roundToEven(value: number): number {
  const floor: number = Math.floor(value);
  const rest: number = value - floor;
  return rest > 0.5 || (rest === 0.5 && floor % 2 === 1) ? floor + 1 : floor;
}

/**
 * Splits the text of a positive number into its digits and the exponent of its first digit.
 *
 * - The text is the shortest one of the number. (ex: `1.5e-7` or `12300`)
 * - The digits have no leading or trailing zeros. (ex: `123` and `4` for `12300`)
 */
function splitDigits(text: string): [string, number] {
  if (text.charCodeAt(0) === 45) {
    text = text.slice(1);
  }
  let exponent: number = 0;
  const e: number = text.indexOf('e');
  if (e >= 0) {
    exponent = Number(text.slice(e + 1));
    text = text.slice(0, e);
  }
  const point: number = text.indexOf('.');
  let digits: string;
  if (point >= 0) {
    digits = text.slice(0, point) + text.slice(point + 1);
    exponent += point - 1;
  } else {
    digits = text;
    exponent += text.length - 1;
  }
  let start: number = 0;
  while (digits.charCodeAt(start) === 48) {
    start++;
    exponent--;
  }
  let end: number = digits.length;
  while (end > start + 1 && digits.charCodeAt(end - 1) === 48) {
    end--;
  }
  return [digits.slice(start, end), exponent];
}

/**
 * Lays out the `digits` of a number with the `exponent` of its first digit, as Rust does.
 *
 * - The text is fixed-point when the `exponent` is from `low` to `high`.
 * - The text has an exponent outside that.
 */
export function layout(negative: boolean, digits: string, exponent: number, low: number, high: number): string {
  let text: string;
  if (exponent < low || exponent > high) {
    const mantissa: string = digits.length === 1 ? digits : digits[0] + '.' + digits.slice(1);
    text = mantissa + (exponent < 0 ? 'e-' : 'e+') + Math.abs(exponent);
  } else if (exponent < 0) {
    text = '0.' + '0'.repeat(-exponent - 1) + digits;
  } else if (digits.length <= exponent + 1) {
    text = digits + '0'.repeat(exponent + 1 - digits.length) + '.0';
  } else {
    text = digits.slice(0, exponent + 1) + '.' + digits.slice(exponent + 1);
  }
  return negative ? '-' + text : text;
}

/**
 * Gets the shortest digits of the positive `f32` `value` and the exponent of the first digit.
 *
 * - The digits are within the half-way points to the next `f32` on each side.
 * - The digits are the closest of the shortest ones.
 * - A tie between two goes to the even digits.
 */
function f32Digits(value: number): [string, number] {
  F32_VALUE[0] = value;
  const bits: number = F32_BITS[0]!;
  const below: number = bits === 1 ? 0 : neighbor(bits - 1);
  const above: number = bits === 0x7f7fffff ? 2 ** 128 : neighbor(bits + 1);
  const low: number = (below + value) / 2;
  const high: number = (value + above) / 2;
  const inclusive: boolean = (bits & 1) === 0;
  for (let precision: number = 1; precision <= 9; precision++) {
    const [digits, exponent]: [string, number] = splitDigits(value.toPrecision(precision));
    const candidate: number = Number(digits[0] + '.' + digits.slice(1) + 'e' + exponent);
    if (isWithin(digits, exponent, candidate, low, high, inclusive)) {
      return tieToEven(value, digits, exponent, precision, low, high, inclusive);
    }
    if (candidate < value) {
      const [up, upExponent]: [string, number] = nextDigits(digits, exponent, precision);
      const upValue: number = Number(up[0] + '.' + up.slice(1) + 'e' + upExponent);
      if (isWithin(up, upExponent, upValue, low, high, inclusive)) {
        return [up, upExponent];
      }
    }
  }
  throw new Error('an f32 always has 9 digits that read back to it');
}

/** Gets the `f32` with the `bits`. */
function neighbor(bits: number): number {
  F32_BITS[0] = bits;
  return F32_VALUE[0]!;
}

/**
 * Checks if the decimal of the `digits` and the `exponent` is within the bounds.
 *
 * - The decimal reads as the `f64` `candidate`.
 *
 * - The bounds are `f64` values, so a `candidate` on one of them needs the exact decimal to tell.
 */
function isWithin(
  digits: string,
  exponent: number,
  candidate: number,
  low: number,
  high: number,
  inclusive: boolean,
): boolean {
  if (candidate > low && candidate < high) {
    return true;
  }
  if (candidate === low || candidate === high) {
    const order: number = compareExact(digits, exponent, candidate);
    if (order === 0) {
      return inclusive;
    }
    return candidate === low ? order > 0 : order < 0;
  }
  return false;
}

/**
 * Gets the closest `digits` of the `precision`.
 *
 * - A tie gets the even ones when they are within the bounds too.
 *
 * - The `digits` are rounded half up, so a tie only changes them when the digits below are even.
 */
function tieToEven(
  value: number,
  digits: string,
  exponent: number,
  precision: number,
  low: number,
  high: number,
  inclusive: boolean,
): [string, number] {
  const [tie, tieExponent]: [string, number] = splitDigits(value.toPrecision(precision + 1));
  if (tie.length !== precision + 1 || tie.charCodeAt(precision) !== 53) {
    return [digits, exponent];
  }
  if ((tie.charCodeAt(precision - 1) - 48) % 2 !== 0 || compareExact(tie, tieExponent, value) !== 0) {
    return [digits, exponent];
  }
  const [down, downExponent]: [string, number] = splitDigits(
    tie.slice(0, precision) + 'e' + (tieExponent - precision + 1),
  );
  const downValue: number = Number(down[0] + '.' + down.slice(1) + 'e' + downExponent);
  if (isWithin(down, downExponent, downValue, low, high, inclusive)) {
    return [down, downExponent];
  }
  return [digits, exponent];
}

/**
 * Gets the digits one unit of the last place above the `digits` of the `precision`.
 *
 * - The exponent of the first digit is returned with them.
 */
function nextDigits(digits: string, exponent: number, precision: number): [string, number] {
  const padded: string = digits.padEnd(precision, '0');
  const next: string = String(BigInt(padded) + 1n);
  return splitDigits(next + 'e' + (exponent - precision + 1));
}

/**
 * Compares the exact decimal of the `digits` with the finite `f64` `value`.
 *
 * - The `exponent` is the one of the first digit.
 *
 * - The decimal and the `value` are scaled to integers, so the compare is exact.
 */
function compareExact(digits: string, exponent: number, value: number): number {
  const [mantissa, power]: [bigint, number] = binaryParts(value);
  let decimal: bigint = BigInt(digits);
  let binary: bigint = mantissa;
  const tens: number = exponent - digits.length + 1;
  if (tens >= 0) {
    decimal *= 10n ** BigInt(tens);
  } else {
    binary *= 10n ** BigInt(-tens);
  }
  if (power >= 0) {
    binary <<= BigInt(power);
  } else {
    decimal <<= BigInt(-power);
  }
  return decimal < binary ? -1 : decimal > binary ? 1 : 0;
}

/** The bytes of an `f64`, split into its parts. */
const F64_VIEW: DataView = new DataView(new ArrayBuffer(8));

/** Splits the positive finite `value` into its integer mantissa and its power of 2. */
function binaryParts(value: number): [bigint, number] {
  F64_VIEW.setFloat64(0, value);
  const high: number = F64_VIEW.getUint32(0);
  const low: number = F64_VIEW.getUint32(4);
  const biased: number = (high >>> 20) & 0x7ff;
  const fraction: bigint = (BigInt(high & 0xfffff) << 32n) | BigInt(low);
  if (biased === 0) {
    return [fraction, -1074];
  }
  return [fraction | (1n << 52n), biased - 1075];
}
