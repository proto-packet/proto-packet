import assert from 'node:assert/strict';
import { test } from 'node:test';
import { array } from '../src/collections.ts';
import { PacketError } from '../src/error.ts';
import { f16Bits, f16FromBits, f16Shortest, f16Text, isF16Bits } from '../src/float16.ts';
import { Float128 } from '../src/float128.ts';
import { parseJson } from '../src/json.ts';
import { bigint, bigintBytes, f128, f16, type Fixed, fixed, p16, p32, p8 } from '../src/numbers.ts';
import { Reader } from '../src/reader.ts';
import { byteArray, char, i64, string, u64 } from '../src/scalars.ts';
import { Writer } from '../src/writer.ts';

/** The bits of the largest `f128`. */
const QUAD_MAX: bigint = 0x7ffe_ffff_ffff_ffff_ffff_ffff_ffff_ffffn;

/** The bits of the `f128` 1. */
const QUAD_ONE: bigint = 0x3fffn << 112n;

/** The sign bit of an `f128`. */
const QUAD_SIGN: bigint = 1n << 127n;

/** The bits of the one NaN of an `f128`. */
const QUAD_NAN: bigint = 0x7fff8n << 108n;

/** Creates the `f128` of the `bits`. */
function quad(bits: bigint): Float128 {
  const value: Float128 | undefined = Float128.fromBits(bits);
  assert.ok(value !== undefined, bits.toString(16));
  return value;
}

/** Creates the `f128` of the `text`. */
function quadText(text: string): Float128 {
  const value: Float128 | undefined = Float128.parse(text);
  assert.ok(value !== undefined, text);
  return value;
}

/** Checks that the `action` fails with a {@link PacketError} of the `reason`. */
function throwsReason(action: () => unknown, reason: string): void {
  assert.throws(action, (error: unknown): boolean => error instanceof PacketError && error.reason === reason);
}

test('an f16 is the nearest f16, with ties to even', (): void => {
  const testCases: [number, number][] = [
    [1, 0x3c00],
    [-2, 0xc000],
    [0.1, 0x2e66],
    [65504, 0x7bff],
    [65519.99, 0x7bff],
    [65520, 0x7c00],
    [1e10, 0x7c00],
    [-1e10, 0xfc00],
    [2 ** -24, 0x0001],
    [2 ** -25, 0x0000],
    [2 ** -25 * 1.000001, 0x0001],
    [3 * 2 ** -25, 0x0002],
    [2 ** -14, 0x0400],
    [2 ** -14 - 2 ** -24, 0x03ff],
    [1 + 2 ** -11, 0x3c00],
    [1 + 3 * 2 ** -11, 0x3c02],
    [-0, 0x0000],
    [NaN, 0x7e00],
    [Infinity, 0x7c00],
    [-Infinity, 0xfc00],
    [1e-300, 0x0000],
    [5e-324, 0x0000],
  ];
  for (const [value, bits] of testCases) {
    assert.equal(f16Bits(value), bits, String(value));
  }

  // every f16 is exact as a number, and is read back from its shortest number
  for (let bits: number = 0; bits <= 0xffff; bits++) {
    if (isF16Bits(bits)) {
      assert.equal(f16Bits(f16FromBits(bits)), bits, bits.toString(16));
      assert.equal(f16Bits(f16Shortest(f16FromBits(bits))), bits, bits.toString(16));
    }
  }

  // the shortest number of an f16 is its shortest decimal, with ties to even
  const shortest: [number, number][] = [
    [0x2e66, 0.1],
    [0x7bff, 65500],
    [0x3c01, 1.001],
    [0x0001, 6e-8],
    [0x03ff, 0.000061],
    [0x5c01, 256.2],
  ];
  for (const [bits, value] of shortest) {
    assert.equal(f16Shortest(f16FromBits(bits)), value, bits.toString(16));
  }
});

test('an f16 is never -0 or a NaN but the one NaN, & is ordered with the NaN last', (): void => {
  const testCases: [number, boolean][] = [
    [0x0000, true],
    [0x8000, false],
    [0x7c00, true],
    [0x7e00, true],
    [0x7e01, false],
    [0x7c01, false],
    [0xfe00, false],
    [0x8001, true],
  ];
  for (const [bits, isValid] of testCases) {
    assert.equal(isF16Bits(bits), isValid, bits.toString(16));
  }
  const ordered: number[] = [-Infinity, -1, -(2 ** -24), 0, 2 ** -24, Infinity, NaN];
  for (let index: number = 1; index < ordered.length; index++) {
    assert.equal(f16.compare(ordered[index - 1]!, ordered[index]!), -1);
  }
  assert.equal(f16.compare(0.1, 0.1000001), 0);
});

test('an f16 is the JSON of its shortest number, & a number is read as the nearest f16', (): void => {
  const testCases: [number, string][] = [
    [0.1, '0.1'],
    [65504, '65500.0'],
    [2 ** -24, '6e-8'],
    [NaN, '"NaN"'],
    [-Infinity, '"-Infinity"'],
  ];
  for (const [value, json] of testCases) {
    assert.equal(f16.toJson(value), json);
  }
  assert.equal(f16.readJson(parseJson('0.1000001'), 1), f16FromBits(0x2e66));
  assert.equal(f16.readJson(parseJson('65519'), 1), 65504);
  for (const json of ['65520', '1e300', '"0.1"', 'null']) {
    throwsReason(() => f16.readJson(parseJson(json), 1), 'InvalidJson');
  }
  // asymmetric power of 2 uses exact IEEE 754 interval
  assert.equal(f16Text(f16FromBits(0x2400)), '0.01563');
  assert.equal(f16Text(f16FromBits(0x3c00)), '1.0');
  // exhaustive check that every finite f16 round-trips through its shortest decimal
  for (let bits: number = 0; bits <= 0xffff; bits++) {
    if (!isF16Bits(bits)) {
      continue;
    }
    const value: number = f16FromBits(bits);
    if (Number.isFinite(value)) {
      assert.equal(f16Bits(Number(f16Text(value))), bits, bits.toString(16));
    }
  }
});

test('an f64 is exact as an f128, & an f128 is the nearest f64', (): void => {
  const exact: [number, bigint][] = [
    [1, QUAD_ONE],
    [-1, QUAD_ONE | QUAD_SIGN],
    [0.5, 0x3ffen << 112n],
    [-0, 0n],
    [NaN, QUAD_NAN],
    [Infinity, 0x7fffn << 112n],
    [5e-324, BigInt(16383 - 1074) << 112n],
    [Number.MAX_VALUE, (0x43fen << 112n) | ((1n << 112n) - (1n << 60n))],
  ];
  for (const [value, bits] of exact) {
    const float: Float128 = Float128.fromNumber(value);
    assert.equal(float.bits, bits, String(value));
    assert.ok(Object.is(float.toNumber(), value === 0 ? 0 : value), String(value));
  }

  // ties to even
  const tie: bigint = QUAD_ONE | (1n << 59n);
  const nearest: [bigint, number][] = [
    [tie, 1],
    [tie | 1n, 1 + Number.EPSILON],
    [tie | (1n << 60n), 1 + 2 * Number.EPSILON],
    [QUAD_MAX, Infinity],
    [1n, 0],
    [BigInt(16383 - 1075) << 112n, 0],
    [(BigInt(16383 - 1075) << 112n) | 1n, 5e-324],
    [(0x43fen << 112n) | ((1n << 112n) - (1n << 59n)), Infinity],
  ];
  for (const [bits, value] of nearest) {
    assert.equal(quad(bits).toNumber(), value, bits.toString(16));
  }
});

test('the text of an f128 is its shortest decimal, & is read back as it', (): void => {
  const testCases: [bigint, string][] = [
    [0n, '0.0'],
    [QUAD_ONE, '1.0'],
    [QUAD_ONE | QUAD_SIGN, '-1.0'],
    [0x3ffb_9999_9999_9999_9999_9999_9999_999an, '0.1'],
    [0x3ffen << 112n, '0.5'],
    [QUAD_NAN, 'NaN'],
    [0x7fffn << 112n, 'Infinity'],
    [0xffffn << 112n, '-Infinity'],
  ];
  for (const [bits, text] of testCases) {
    assert.equal(quad(bits).toString(), text, bits.toString(16));
    assert.equal(quadText(text).bits, bits, text);
  }
  const texts: [string, string][] = [
    ['1e15', '1000000000000000.0'],
    ['1e16', '1e+16'],
    ['12345.678', '12345.678'],
    ['0.00001', '0.00001'],
    ['0.000001', '1e-6'],
    ['-1.5e-300', '-1.5e-300'],
    ['1.189731495357231765085759326628007e4932', '1.189731495357231765085759326628007e+4932'],
    ['6.475175119438025110924438958227647e-4966', '6e-4966'],
    ['1e5000', 'Infinity'],
    ['-1e5000', '-Infinity'],
    ['1e-5000', '0.0'],
    ['-0', '0.0'],
    ['0012.50', '12.5'],
    ['3.3e-4966', '6e-4966'],
    ['3.2e-4966', '0.0'],
    ['1E+2', '100.0'],
  ];
  for (const [text, expected] of texts) {
    assert.equal(quadText(text).toString(), expected, text);
  }
  assert.equal(quadText('1.189731495357231765085759326628007e4932').bits, QUAD_MAX);
  assert.equal(quadText('6e-4966').bits, 1n);

  // the f128 of each f64 is read back from its text
  for (const value of [0.1, 1 / 3, 2 / 3, 1e-310, 123456789, Number.MAX_VALUE, 2 ** -1022]) {
    const float: Float128 = Float128.fromNumber(value);
    assert.equal(quadText(float.toString()).bits, float.bits, String(value));
  }

  // asymmetric power of 2, >1000 digits, and large zero-runs canceling large exponents
  assert.equal(quadText('0.' + '0'.repeat(1_000_000) + '1e+1000001').toString(), '1.0');
  assert.equal(quadText('1' + '0'.repeat(1_000_001) + 'e-1000001').toString(), '1.0');
  assert.equal(quadText('1.' + '0'.repeat(1_500) + '5').bits, Float128.fromNumber(1).bits);
  assert.equal(quadText('1'.repeat(1001)).isFinite(), true);
  // 2^-113 has an asymmetric lower boundary; verify exact shortest round-trip
  const powerOfTwo: Float128 = quad(BigInt(16383 - 113) << 112n);
  const powerText: string = powerOfTwo.toString();
  assert.equal(quadText(powerText).bits, powerOfTwo.bits);

  // text that isn't a number isn't read
  for (const text of ['', '-', '1.', '.5', '1e', '1e+', '+1', ' 1', '1 ', '0x1', 'inf', 'nan', '1,5']) {
    assert.equal(Float128.parse(text), undefined, text);
  }
});

test('an f128 is never -0 or a NaN but the one NaN, & is ordered with the NaN last', (): void => {
  const testCases: [bigint, boolean][] = [
    [0n, true],
    [QUAD_SIGN, false],
    [QUAD_NAN, true],
    [QUAD_NAN | 1n, false],
    [QUAD_NAN | QUAD_SIGN, false],
    [(0x7fffn << 112n) | 1n, false],
    [-1n, false],
    [1n << 128n, false],
  ];
  for (const [bits, isValid] of testCases) {
    assert.equal(Float128.isValidBits(bits), isValid, bits.toString(16));
  }
  assert.equal(Float128.fromBitsNormalized(QUAD_SIGN).bits, 0n);
  assert.equal(Float128.fromBitsNormalized(QUAD_NAN | 1n), Float128.NAN);
  const ordered: Float128[] = [
    Float128.NEG_INFINITY,
    quad(QUAD_ONE | QUAD_SIGN),
    quad(0n),
    quad(1n),
    Float128.INFINITY,
    Float128.NAN,
  ];
  for (let index: number = 1; index < ordered.length; index++) {
    assert.equal(f128.compare(ordered[index - 1]!, ordered[index]!), -1);
  }

  // its JSON is always text
  assert.equal(f128.toJson(quad(QUAD_MAX)), '"1.189731495357231765085759326628007e+4932"');
  assert.equal(f128.readJson(parseJson('"0.1"'), 1).bits, quadText('0.1').bits);
  for (const json of ['0.1', '"0.1x"', 'null']) {
    throwsReason(() => f128.readJson(parseJson(json), 1), 'InvalidJson');
  }
  throwsReason(() => f128.toJson(1 as unknown as Float128), 'InvalidValue');
});

test('a fixed<P, S> is its scaled bigint, & its text has exactly S digits after the point', (): void => {
  const price: Fixed = fixed(10, 2);
  assert.deepEqual([price.size, fixed(18, 0).size, fixed(19, 0).size], [8, 8, 16]);
  const testCases: [bigint, string][] = [
    [0n, '0.00'],
    [1250n, '12.50'],
    [-5n, '-0.05'],
    [-100n, '-1.00'],
    [9_999_999_999n, '99999999.99'],
    [-9_999_999_999n, '-99999999.99'],
  ];
  for (const [scaled, text] of testCases) {
    assert.equal(price.text(scaled), text);
    assert.equal(price.parse(text), scaled);
  }
  assert.equal(fixed(5, 0).text(-12n), '-12');
  assert.equal(fixed(38, 38).text(-(10n ** 38n - 1n)), '-0.' + '9'.repeat(38));
  assert.equal(fixed(38, 0).text(10n ** 38n - 1n), '9'.repeat(38));
  assert.equal(price.toNumber(1250n), 12.5);

  // fewer digits after the point are read too, and nothing is rounded
  const parsed: [string, bigint | undefined][] = [
    ['12', 1200n],
    ['12.5', 1250n],
    ['-0', 0n],
    ['-0.00', 0n],
    ['007.10', 710n],
    ['12.505', undefined],
    ['100000000', undefined],
    ['', undefined],
    ['-', undefined],
    ['12.', undefined],
    ['.5', undefined],
    ['+1', undefined],
    ['1e2', undefined],
    [' 1', undefined],
    ['1-', undefined],
    ['1.2.3', undefined],
  ];
  for (const [text, scaled] of parsed) {
    assert.equal(price.parse(text), scaled, text);
  }
  assert.equal(fixed(5, 0).parse('1.5'), undefined);

  // a scaled integer of more than P digits isn't a value
  throwsReason(() => price.text(10_000_000_000n), 'InvalidValue');
  throwsReason(() => price.text(12 as unknown as bigint), 'InvalidValue');
  const bytes: Uint8Array = new Uint8Array(8);
  new DataView(bytes.buffer).setBigInt64(0, -10_000_000_000n, true);
  throwsReason(() => price.read(new Reader(bytes), 0, 8, 1), 'InvalidFixed');

  // its JSON is its text, and shorter text and an integer number are read, but a float number or more digits aren't
  assert.equal(price.toJson(-50n), '"-0.50"');
  assert.equal(price.readJson(parseJson('"7.5"'), 1), 750n);
  assert.equal(price.readJson(parseJson('-7'), 1), -700n);
  for (const json of ['"7.555"', '7.5', '"1000000000"', '10000000000', '"x"', '-0']) {
    throwsReason(() => price.readJson(parseJson(json), 1), 'InvalidJson');
  }
  assert.equal(price.key?.text(200n), '2.00');
  assert.equal(price.key?.parse('2'), 200n);
});

test('a probability is a number from 0 to 1, written as the nearest bits / max', (): void => {
  assert.equal(p8.fromBits(0), 0);
  assert.equal(p8.fromBits(255), 1);
  assert.equal(p32.toBits(1), 0xffff_ffff);
  assert.equal(p8.fromBits(51), 0.2);
  assert.equal(p16.fromBits(32768), 32768 / 65535);
  throwsReason(() => p8.fromBits(256), 'InvalidValue');

  // the nearest probability, clamped to 0 and 1
  const testCases: [number, number][] = [
    [0, 0],
    [1, 255],
    [0.5, 128],
    [0.2, 51],
    [0.001, 0],
    [0.002, 1],
    [-0.5, 0],
    [1.5, 255],
    [NaN, 0],
    [Infinity, 255],
    [-Infinity, 0],
  ];
  for (const [value, bits] of testCases) {
    assert.equal(p8.toBits(p8.nearest(value)), bits, String(value));
  }

  // a number that isn't from 0 to 1 isn't written
  for (const value of [-0.1, 1.01, NaN]) {
    throwsReason(() => p8.toBits(value), 'InvalidValue');
  }

  // every probability is read back from its number
  for (let bits: number = 0; bits <= 0xffff; bits++) {
    assert.equal(p16.toBits(p16.fromBits(bits)), bits);
  }
  for (const bits of [0, 1, 2, 0x7fff_ffff, 0x8000_0000, 0xffff_fffe, 0xffff_ffff]) {
    assert.equal(p32.toBits(p32.fromBits(bits)), bits);
  }
  assert.equal(p8.compare(p8.fromBits(1), p8.fromBits(2)), -1);
  assert.equal(p8.compare(0.2, 0.2001), 0);

  // its JSON is its number, and a number from 0 to 1 is read as the nearest probability
  assert.equal(p8.toJson(p8.fromBits(51)), '0.2');
  assert.equal(p32.toJson(1), '1.0');
  assert.equal(p32.toJson(p32.fromBits(Math.floor(0xffff_ffff / 3))), '0.3333333333333333');
  assert.equal(p8.readJson(parseJson('1'), 1), 1);
  assert.equal(p8.readJson(parseJson('0.5'), 1), 128 / 255);
  assert.ok(Object.is(p8.readJson(parseJson('-0'), 1), 0));
  for (const json of ['-0.1', '1.01', '2', '-1', '"0.5"', '1e400']) {
    throwsReason(() => p8.readJson(parseJson(json), 1), 'InvalidJson');
  }
});

test("a bigint is its fewest two's complement bytes, & 0 has none", (): void => {
  const testCases: [bigint, number[]][] = [
    [0n, []],
    [1n, [0x01]],
    [-1n, [0xff]],
    [127n, [0x7f]],
    [128n, [0x80, 0x00]],
    [-128n, [0x80]],
    [-129n, [0x7f, 0xff]],
    [255n, [0xff, 0x00]],
    [256n, [0x00, 0x01]],
    [-256n, [0x00, 0xff]],
    [-(2n ** 63n), [0, 0, 0, 0, 0, 0, 0, 0x80]],
    [2n ** 64n - 1n, [0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00]],
  ];
  for (const [value, bytes] of testCases) {
    assert.deepEqual([...bigintBytes(value)], bytes, String(value));
    const encoded: Uint8Array = Uint8Array.from(bytes);
    assert.equal(bigint.read(new Reader(encoded), 0, encoded.length, 1), value);
  }

  // more bytes than the fewest are rejected
  for (const bytes of [[0x00], [0x7f, 0x00], [0xff, 0xff], [0x80, 0xff], [0x01, 0x00, 0x00], [0x00, 0x00]]) {
    const encoded: Uint8Array = Uint8Array.from(bytes);
    throwsReason(() => bigint.check(new Reader(encoded), 0, encoded.length, 1), 'InvalidBigInt');
  }

  // a large one, and every one near the edges of its bytes
  const large: bigint = -123456789012345678901234567890123456789012345678901234567890n;
  for (let bits: bigint = 0n; bits <= 200n; bits++) {
    for (const value of [2n ** bits, 2n ** bits - 1n, -(2n ** bits), -(2n ** bits) - 1n, large]) {
      const encoded: Uint8Array = bigintBytes(value);
      assert.equal(bigint.read(new Reader(encoded), 0, encoded.length, 1), value);
    }
  }

  // its JSON is its decimal text, and an integer number is read too
  assert.equal(bigint.toJson(-129n), '"-129"');
  assert.equal(bigint.readJson(parseJson('"-0"'), 1), 0n);
  assert.equal(bigint.readJson(parseJson('"007"'), 1), 7n);
  assert.equal(bigint.readJson(parseJson('-5'), 1), -5n);
  for (const json of ['"1.5"', '""', '1.5', '"+1"', '"1e3"', '" 1"', '18446744073709551616']) {
    throwsReason(() => bigint.readJson(parseJson(json), 1), 'InvalidJson');
  }
  assert.equal(bigint.key?.parse('-1'), -1n);
  throwsReason(() => bigint.toJson(1 as unknown as bigint), 'InvalidValue');
});

test('runtime hardening covers f32 underflow, leading zeros, lone surrogates, and zero-length arrays', (): void => {
  // Writer.f32 canonicalizes negative values that underflow to -0.0f32
  for (const tiny of [-1e-50, -Number.MIN_VALUE, -0]) {
    const w: Writer = new Writer();
    w.f32(tiny);
    const encoded: Uint8Array = w.finish();
    assert.deepEqual([...encoded], [0, 0, 0, 0]);
    assert.ok(Object.is(new Reader(encoded).f32(0), 0));
  }

  // leading zeros and huge digit strings in fixed, bigint, and quoted integers
  const money: Fixed = fixed(10, 2);
  assert.equal(money.parse('0'.repeat(10_000) + '12.50'), 1250n);
  assert.equal(money.parse('1' + '0'.repeat(10_000)), undefined);
  assert.equal(bigint.readJson(parseJson('"' + '0'.repeat(10_000) + '7"'), 1), 7n);
  assert.equal(u64.readJson(parseJson('"' + '0'.repeat(10_000) + '42"'), 1), 42n);
  throwsReason(() => u64.readJson(parseJson('"+42"'), 1), 'InvalidJson');
  throwsReason(() => i64.readJson(parseJson('"+42"'), 1), 'InvalidJson');
  throwsReason(() => u64.readJson(parseJson('"' + '9'.repeat(10_000) + '"'), 1), 'InvalidJson');

  // char rejects lone surrogates even when parseChar is reached directly via key.parse
  throwsReason(() => char.key?.parse('\ud800'), 'InvalidJson');
  throwsReason(() => char.key?.parse('\udfff'), 'InvalidJson');

  // oversized fixed-length arrays and base64 byte arrays reject before decoding elements
  const fixedStrs = array(string, 2);
  throwsReason(() => fixedStrs.readJson([1, 2, 3] as unknown as string[], 1), 'InvalidJson');
  const fixedBytes = byteArray(2);
  throwsReason(() => fixedBytes.readJson('AAAA' + 'A'.repeat(1000), 1), 'InvalidJson');

  // zero-length variable-size array rejects trailing bytes
  const emptyVarArray = array(string, 0);
  const w: Writer = new Writer();
  emptyVarArray.write(w, [], 1);
  assert.equal(w.finish().length, 0);
  assert.deepEqual(emptyVarArray.read(new Reader(new Uint8Array()), 0, 0, 1), []);
  throwsReason(() => emptyVarArray.read(new Reader(Uint8Array.of(1)), 0, 1, 1), 'TooLong');
  throwsReason(() => emptyVarArray.check(new Reader(Uint8Array.of(1)), 0, 1, 1), 'TooLong');
});
