import assert from 'node:assert/strict';
import { test } from 'node:test';
import { Collections, CollectionsBuf } from '../src/messages/collections.js';
import { IntegerFields, IntegerFieldsBuf } from '../src/messages/fields.js';
import { hex } from './support.js';

/** The mask of 64 bits. */
const MASK = (1n << 64n) - 1n;

/** A generator of pseudo-random numbers, so a test goes through many orders of changes, the same ones each time. */
class Steps {
  /**
   * Creates a new generator from the `state`.
   *
   * @param {bigint} state
   */
  constructor(state) {
    /** @type {bigint} */
    this.state = state;
  }

  /**
   * Gets the next number below the `limit`.
   *
   * @param {number} limit
   * @returns {number}
   */
  next(limit) {
    this.state = (this.state * 6_364_136_223_846_793_005n + 1_442_695_040_888_963_407n) & MASK;
    return Number((this.state >> 33n) % BigInt(limit));
  }

  /**
   * Gets the next number of 64 bits, from three steps.
   *
   * @returns {bigint}
   */
  nextBits() {
    return (BigInt(this.next(2 ** 31)) << 33n) | (BigInt(this.next(2 ** 31)) << 2n) | BigInt(this.next(4));
  }
}

/**
 * Gets a number of 128 bits from the `value`, with the `value` as its high half.
 *
 * @param {bigint} value
 * @returns {bigint}
 */
function wide(value) {
  return (value << 64n) | (~value & MASK);
}

test('a field that is added or removed moves the others, & the buf stays the encoding of the value', () => {
  const steps = new Steps(7n);
  for (let run = 0; run < 20; run++) {
    /** @type {import('../src/messages/fields.js').IntegerFields} */
    const native = {};
    const buf = IntegerFieldsBuf.from(native);
    for (let step = 0; step < 100; step++) {
      const field = steps.next(10);
      const value = steps.next(3) !== 0 ? steps.nextBits() : undefined;
      /** @type {(bits: number, signed: boolean) => number | undefined} */
      const small = (bits, signed) =>
        value === undefined ? undefined : Number(signed ? BigInt.asIntN(bits, value) : BigInt.asUintN(bits, value));
      switch (field) {
        case 0:
          native.one = buf.one = small(8, false);
          break;
        case 1:
          native.two = buf.two = small(16, false);
          break;
        case 2:
          native.three = buf.three = small(32, false);
          break;
        case 3:
          native.four = buf.four = value;
          break;
        case 4:
          native.five = buf.five = value === undefined ? undefined : wide(value);
          break;
        case 5:
          native.six = buf.six = small(8, true);
          break;
        case 6:
          native.seven = buf.seven = small(16, true);
          break;
        case 7:
          native.eight = buf.eight = small(32, true);
          break;
        case 8:
          native.nine = buf.nine = value === undefined ? undefined : BigInt.asIntN(64, value);
          break;
        default:
          native.ten = buf.ten = value === undefined ? undefined : BigInt.asIntN(128, wide(value));
      }
      const message = `run: ${run}, step: ${step}`;
      assert.equal(hex(buf.$bytes), hex(IntegerFields.encode(native)), message);
      assert.ok(IntegerFields.equals(buf.$decode(), native), message);
    }
    assert.ok(new IntegerFieldsBuf(buf.$bytes));
  }
});

test('the values of a field of a variable size move too', () => {
  const steps = new Steps(11n);
  for (let run = 0; run < 20; run++) {
    /** @type {import('../src/messages/collections.js').Collections} */
    const native = {};
    const buf = CollectionsBuf.from(native);
    for (let step = 0; step < 100; step++) {
      const isPresent = steps.next(3) !== 0;
      const length = steps.next(4);
      switch (steps.next(3)) {
        case 0:
          native.one = buf.one = isPresent ? Array.from({ length }, (_, index) => index) : undefined;
          break;
        case 1:
          native.two = buf.two = isPresent ? Array.from({ length }, (_, index) => 'x'.repeat(index)) : undefined;
          break;
        default:
          native.four = buf.four = isPresent ? [length, length, length] : undefined;
      }
      const message = `run: ${run}, step: ${step}`;
      assert.ok(Collections.equals(buf.$decode(), native), message);
      assert.equal(hex(buf.$bytes), hex(Collections.encode(native)), message);
    }
    assert.ok(new CollectionsBuf(buf.$bytes));
  }
});
