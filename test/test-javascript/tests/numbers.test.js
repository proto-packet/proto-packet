import assert from 'node:assert/strict';
import { test } from 'node:test';
import { Float128, f16Round } from 'proto-packet';
import { BigIntCase, BigIntFields } from '../src/numbers/big_ints.js';
import { FixedMessage, Prices, PricesMut } from '../src/numbers/fixed.js';
import { FloatMessage, Halves, Quads } from '../src/numbers/floats.js';
import { Odds, ProbabilityFields } from '../src/numbers/probabilities.js';
import { bytes, checkOneEncoding, hex, throwsReason } from './support.js';

/**
 * Creates the `f128` of the `text`.
 *
 * @param {string} text
 * @returns {Float128}
 */
function quad(text) {
  const value = Float128.parse(text);
  assert.ok(value !== undefined, text);
  return value;
}

test('an f16 is a number rounded to an f16, & an f128 is a Float128', () => {
  const halves = Halves.decode(Halves.encode({ a: 0.1, b: NaN }));
  assert.equal(halves.a, f16Round(0.1));
  assert.equal(Halves.toJson(halves), '{"a":0.1,"b":"NaN"}');
  throwsReason(() => Halves.decode(bytes('003c0080')), 'InvalidFloat');

  /** @type {import('../src/numbers/floats.js').Quads} */
  const quads = { a: quad('0.1'), b: Float128.INFINITY };
  assert.equal(Quads.toJson(quads), '{"a":"0.1","b":"Infinity"}');
  assert.ok(Quads.equals(Quads.decode(Quads.encode(quads)), quads));
  throwsReason(() => Quads.fromJson('{"a":0.1,"b":"0"}'), 'InvalidJson');
  assert.equal(FloatMessage.toJson({ one: 65504, three: [Float128.NAN] }), '{"one":65500.0,"three":["NaN"]}');
});

test('a fixed<P, S> is its scaled bigint, & its JSON is its text', () => {
  const encoded = Prices.encode({ low: 999n, high: 1250n });
  assert.equal(Prices.toJson(Prices.decode(encoded)), '{"low":"9.99","high":"12.50"}');
  new PricesMut(encoded).low = -5n;
  assert.deepEqual(Prices.decode(encoded), { low: -5n, high: 1250n });
  throwsReason(() => Prices.encode({ low: 10_000_000_000n, high: 0n }), 'InvalidValue');
  throwsReason(() => Prices.fromJson('{"low":"9.999","high":"1"}'), 'InvalidJson');
  /** @type {import('../src/numbers/fixed.js').FixedMessage} */
  const message = { three: new Map([[200n, 'two']]) };
  assert.equal(FixedMessage.toJson(message), '{"three":{"2.00":"two"}}');
  assert.deepEqual(FixedMessage.fromJson('{"three":{"2":"two"}}'), message);
});

test('a probability is a number from 0 to 1, written as its nearest bits', () => {
  const encoded = Odds.encode({ win: 1, loss: 0.25 });
  assert.equal(hex(encoded), 'ffff0040');
  assert.deepEqual(Odds.decode(encoded), { win: 1, loss: 16384 / 65535 });
  throwsReason(() => Odds.encode({ win: 1.5, loss: 0 }), 'InvalidValue');
  throwsReason(() => Odds.fromJson('{"win":2,"loss":0}'), 'InvalidJson');
  /** @type {import('../src/numbers/probabilities.js').ProbabilityFields} */
  const fields = { one: 0.2, two: 0, three: 1, five: [], six: [0, 0.5, 1], seven: new Map([[1, 0]]), eight: [] };
  assert.match(ProbabilityFields.toJson(fields), /"one":0\.2,.*"seven":\[\[1\.0,0\.0\]\]/);
  checkOneEncoding(ProbabilityFields, ProbabilityFields.encode(fields));
});

test('a bigint is its fewest bytes, & its JSON is its decimal text', () => {
  /** @type {import('../src/numbers/big_ints.js').BigIntFields} */
  const value = { one: -129n, three: [2n ** 64n], four: [0n, 1n], five: new Set([1n, -1n]), six: new Map([[7n, 0n]]) };
  const encoded = BigIntFields.encode(value);
  assert.ok(BigIntFields.equals(BigIntFields.decode(encoded), value));
  assert.equal(
    BigIntFields.toJson(value),
    '{"one":"-129","three":["18446744073709551616"],"four":["0","1"],"five":["-1","1"],"six":{"7":"0"}}',
  );
  assert.equal(hex(BigIntCase.encode({ case: 'Value', value: -129n })), '01007fff');
  throwsReason(() => BigIntCase.decode(bytes('01007f00')), 'InvalidBigInt');
  checkOneEncoding(BigIntFields, encoded);
});
