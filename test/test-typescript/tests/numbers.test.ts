import assert from 'node:assert/strict';
import { test } from 'node:test';
import * as pp from 'proto-packet';
import { BigIntCase, BigIntCaseRef, BigIntFields, BigIntFieldsBuf, BigIntMessage } from '../src/numbers/big_ints.ts';
import { FixedCase, FixedFields, FixedMessage, Prices, PricesMut } from '../src/numbers/fixed.ts';
import { FloatCase, FloatFields, FloatMessage, Halves, HalvesMut, Quads, QuadsRef } from '../src/numbers/floats.ts';
import { Odds, OddsBuf, ProbabilityCase, ProbabilityFields, ProbabilityMessage } from '../src/numbers/probabilities.ts';
import { bytes, checkOneEncoding, hex, throwsReason } from './support.ts';

/** Creates the `f128` of the `text`. */
function quad(text: string): pp.Float128 {
  const value: pp.Float128 | undefined = pp.Float128.parse(text);
  assert.ok(value !== undefined, text);
  return value;
}

/** Gets the hex of the little-endian bytes of the `value` of the `size`. */
function le(value: bigint, size: number): string {
  return hex(
    Uint8Array.from({ length: size }, (_: unknown, index: number): number =>
      Number((value >> BigInt(8 * index)) & 0xffn),
    ),
  );
}

test('an f16 is a number rounded to an f16, & an f128 is a Float128', (): void => {
  const value: Halves = { a: 0.1, b: NaN };
  const decoded: Halves = Halves.decode(Halves.encode(value));
  assert.equal(decoded.a, pp.f16Round(0.1));
  assert.equal(hex(Halves.encode(value)), '662e007e');
  assert.equal(Halves.toJson(decoded), '{"a":0.1,"b":"NaN"}');
  assert.equal(Halves.toJson({ a: 65504, b: -(2 ** -24) }), '{"a":65500.0,"b":-6e-8}');
  assert.ok(Object.is(Halves.decode(Halves.encode({ a: -0, b: -1e-10 })).b, 0));

  // a mut sets an f16 in place, rounded
  const halves: Uint8Array = Halves.encode({ a: 1, b: 2 });
  new HalvesMut(halves).b = 0.1;
  assert.equal(hex(halves), '003c662e');

  // an f128 is its bits, and its JSON is its text
  const quads: Quads = { a: quad('0.1'), b: pp.Float128.NEG_INFINITY };
  const encoded: Uint8Array = Quads.encode(quads);
  assert.equal(hex(encoded), le(quads.a.bits, 16) + le(quads.b.bits, 16));
  assert.equal(Quads.toJson(quads), '{"a":"0.1","b":"-Infinity"}');
  assert.ok(Quads.equals(Quads.fromJson('{"a":"1e-1","b":"-Infinity"}'), quads));
  assert.equal(new QuadsRef(encoded).a.toString(), '0.1');
  throwsReason(() => Quads.fromJson('{"a":0.1,"b":"0"}'), 'InvalidJson');
  throwsReason(() => Quads.encode({ a: 0.1 as unknown as pp.Float128, b: quads.b }), 'InvalidValue');
});

test('an f16 & an f128 are never -0 or a NaN but the one NaN, wherever they are', (): void => {
  const one: string = '003c';
  for (const bad of ['0080', '017e', '00fe']) {
    throwsReason(() => Halves.decode(bytes(one + bad)), 'InvalidFloat');
    throwsReason(() => FloatCase.decode(bytes('0100' + bad)), 'InvalidFloat');
  }
  const quadOne: string = le(0x3fffn << 112n, 16);
  for (const bad of [1n << 127n, (0x7fff8n << 108n) | 1n]) {
    throwsReason(() => Quads.decode(bytes(quadOne + le(bad, 16))), 'InvalidFloat');
    throwsReason(() => FloatCase.decode(bytes('0200' + le(bad, 16))), 'InvalidFloat');
  }
  const message: Uint8Array = FloatMessage.encode({ two: quad('1') });
  message.set(bytes(le(1n << 127n, 16)), message.length - 16);
  throwsReason(() => FloatMessage.decode(message), 'InvalidFloat');
});

test('a set & a map of floats are in order, & a map of f128 keys is a list of entries', (): void => {
  const value: FloatFields = {
    one: 0,
    two: quad('0'),
    five: [],
    six: [quad('0'), quad('0')],
    seven: new Set([NaN, 1, -Infinity, 0.1]),
    eight: new Map([
      [pp.Float128.NAN, 1],
      [quad('-1'), 2],
    ]),
    nine: [],
    ten: [],
  };
  const json: string = FloatFields.toJson(value);
  assert.match(json, /"seven":\["-Infinity",0\.1,1\.0,"NaN"\]/);
  assert.match(json, /"eight":\[\["-1\.0",2\.0\],\["NaN",1\.0\]\]/);
  assert.ok(FloatFields.equals(FloatFields.fromJson(json), value));
  checkOneEncoding(FloatFields, FloatFields.encode(value));

  // two values that round to the same f16 are equal, so a set can't have both
  throwsReason(() => FloatFields.encode({ ...value, seven: new Set([0.1, 0.1000001]) }), 'InvalidSet');
});

test('a fixed<P, S> is its scaled bigint, & its JSON is its text', (): void => {
  const prices: Prices = { low: 999n, high: 9_999_999_999n };
  const encoded: Uint8Array = Prices.encode(prices);
  assert.equal(hex(encoded), le(999n, 8) + le(9_999_999_999n, 8));
  assert.equal(Prices.toJson(prices), '{"low":"9.99","high":"99999999.99"}');
  assert.deepEqual(Prices.fromJson('{"low":"9.99","high":99999999}'), { low: 999n, high: 9_999_999_900n });
  throwsReason(() => Prices.fromJson('{"low":"9.999","high":"1"}'), 'InvalidJson');
  throwsReason(() => Prices.fromJson('{"low":9.99,"high":"1"}'), 'InvalidJson');

  // a scaled integer of more than P digits isn't written, and isn't read
  throwsReason(() => Prices.encode({ ...prices, low: 10_000_000_000n }), 'InvalidValue');
  throwsReason(() => Prices.encode({ ...prices, low: 9.99 as unknown as bigint }), 'InvalidValue');
  const mut: PricesMut = new PricesMut(encoded);
  throwsReason(() => {
    mut.low = -10_000_000_000n;
  }, 'InvalidValue');
  mut.low = -1n;
  assert.equal(Prices.toJson(Prices.decode(encoded)), '{"low":"-0.01","high":"99999999.99"}');
  for (const bad of [10_000_000_000n, -10_000_000_000n, -(2n ** 63n)]) {
    throwsReason(() => Prices.decode(bytes(le(100n, 8) + le(bad, 8))), 'InvalidFixed');
    throwsReason(() => FixedCase.decode(bytes('0100' + le(bad, 8))), 'InvalidFixed');
  }
  const max: bigint = 10n ** 38n - 1n;
  for (const bad of [max + 1n, -max - 1n, 2n ** 127n - 1n]) {
    throwsReason(() => FixedCase.decode(bytes('0200' + le(bad, 16))), 'InvalidFixed');
  }

  // a decimal is a text key, and a set of decimals is in order
  const message: FixedMessage = {
    one: -50n,
    two: max,
    three: new Map([
      [200n, 'two'],
      [-200n, 'minus two'],
    ]),
  };
  assert.equal(
    FixedMessage.toJson(message),
    `{"one":"-0.50","two":"${'9'.repeat(38)}","three":{"-2.00":"minus two","2.00":"two"}}`,
  );
  assert.deepEqual(FixedMessage.fromJson(FixedMessage.toJson(message)), message);
  const fields: FixedFields = FixedFields.fromJson(
    '{"one":"0","two":"0","three":"0","four":"9","six":[],"seven":["0","0"],"eight":["5","-5"],"nine":{"1":"2"},"ten":[]}',
  );
  assert.deepEqual([...fields.eight], [-5n, 5n]);
  assert.deepEqual(fields.nine, new Map([[100n, 200000n]]));
  throwsReason(() => FixedFields.encode({ ...fields, four: 10n }), 'InvalidValue');
});

test('a probability is a number from 0 to 1, written as its nearest bits', (): void => {
  const odds: Odds = { win: 1, loss: 0.25 };
  const encoded: Uint8Array = Odds.encode(odds);
  assert.equal(hex(encoded), 'ffff0040');
  const decoded: Odds = Odds.decode(encoded);
  assert.equal(decoded.loss, 16384 / 65535);
  assert.equal(hex(Odds.encode(decoded)), hex(encoded));
  assert.equal(Odds.toJson(decoded), '{"win":1.0,"loss":0.2500038147554742}');
  assert.deepEqual(Odds.fromJson('{"win":1,"loss":0.25}'), decoded);

  // a number that isn't from 0 to 1 isn't written, and isn't read
  for (const bad of [-0.1, 1.01, NaN]) {
    throwsReason(() => Odds.encode({ ...odds, win: bad }), 'InvalidValue');
  }
  for (const bad of ['-0.1', '1.01', '2', '"0.5"']) {
    throwsReason(() => Odds.fromJson(`{"win":${bad},"loss":0}`), 'InvalidJson');
  }

  // a buf sets one in place
  const buf: OddsBuf = new OddsBuf(encoded);
  buf.loss = 1;
  assert.equal(hex(buf.$bytes), 'ffffffff');

  // a map of probability keys is a list of entries, and every bit pattern is a probability
  const fields: ProbabilityFields = ProbabilityFields.decode(
    ProbabilityFields.encode({
      one: 0.2,
      two: 0,
      three: 1,
      five: [],
      six: [0, 0.5, 1],
      seven: new Map([[1, 0.5]]),
      eight: [],
    }),
  );
  assert.equal(fields.one, 0.2);
  assert.match(ProbabilityFields.toJson(fields), /"seven":\[\[1\.0,0\.5000000001164153\]\]/);
  assert.equal(hex(ProbabilityCase.encode({ case: 'ThirtyTwo', value: 0x0102_0304 / 0xffff_ffff })), '020004030201');
  assert.equal(ProbabilityMessage.toJson({ one: 51 / 255, two: 1 }), '{"one":0.2,"two":1.0}');
});

test('a bigint is its fewest bytes, in the tail of a struct', (): void => {
  const value: BigIntFields = {
    one: -129n,
    two: 0n,
    three: [0n, 2n ** 64n],
    four: [128n, -1n],
    five: new Set([1n, -1n]),
    six: new Map([[7n, -7n]]),
  };
  const encoded: Uint8Array = BigIntFields.encode(value);
  assert.deepEqual(BigIntFields.decode(encoded), { ...value, five: new Set([-1n, 1n]) });
  assert.equal(
    BigIntFields.toJson(value),
    '{"one":"-129","two":"0","three":["0","18446744073709551616"],"four":["128","-1"],"five":["-1","1"],"six":{"7":"-7"}}',
  );
  assert.deepEqual(
    BigIntFields.fromJson('{"one":-129,"two":"0","three":[],"four":[1,2],"five":[],"six":{}}').one,
    -129n,
  );
  throwsReason(() => BigIntFields.fromJson('{"one":"1.0","three":[],"four":[1,2],"five":[],"six":{}}'), 'InvalidJson');
  throwsReason(() => BigIntFields.encode({ ...value, one: 1 as unknown as bigint }), 'InvalidValue');
  checkOneEncoding(BigIntFields, encoded);

  // a buf sets one in the tail, and moves the others
  const buf: BigIntFieldsBuf = new BigIntFieldsBuf(encoded);
  buf.one = -(2n ** 100n);
  buf.two = undefined;
  assert.equal(hex(buf.$bytes), hex(BigIntFields.encode({ ...value, one: -(2n ** 100n), two: undefined })));

  // a case is its bytes after the tag, and extra sign bytes fail
  assert.equal(hex(BigIntCase.encode({ case: 'Value', value: -129n })), '01007fff');
  assert.equal(new BigIntCaseRef(bytes('01007fff')).value, -129n);
  for (const bad of ['010000', '01007f00', '0100ffff', '010080ff']) {
    throwsReason(() => BigIntCase.decode(bytes(bad)), 'InvalidBigInt');
  }
  const message: Uint8Array = BigIntMessage.encode({ one: 1n });
  message[message.length - 1] = 0;
  throwsReason(() => BigIntMessage.decode(message), 'InvalidBigInt');
});
