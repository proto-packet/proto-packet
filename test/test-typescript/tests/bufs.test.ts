import assert from 'node:assert/strict';
import { test } from 'node:test';
import { Collections, CollectionsBuf } from '../src/messages/collections.ts';
import { IntegerFields, IntegerFieldsBuf, ListFields, ListFieldsBuf } from '../src/messages/fields.ts';
import { hex } from './support.ts';

/** The mask of 64 bits. */
const MASK: bigint = (1n << 64n) - 1n;

/** A generator of pseudo-random numbers, so a test goes through many orders of changes, the same ones each time. */
class Steps {
  /** The state, of 64 bits. */
  private state: bigint;

  /** Creates a new generator from the `state`. */
  constructor(state: bigint) {
    this.state = state;
  }

  /** Gets the next number below the `limit`. */
  next(limit: number): number {
    this.state = (this.state * 6_364_136_223_846_793_005n + 1_442_695_040_888_963_407n) & MASK;
    return Number((this.state >> 33n) % BigInt(limit));
  }

  /** Gets the next number of 64 bits, from three steps. */
  nextBits(): bigint {
    return (BigInt(this.next(2 ** 31)) << 33n) | (BigInt(this.next(2 ** 31)) << 2n) | BigInt(this.next(4));
  }
}

/** Gets a number of 128 bits from the `value`, with the `value` as its high half. */
function wide(value: bigint): bigint {
  return (value << 64n) | (~value & MASK);
}

test('a field that is added or removed moves the others, & the buf stays the encoding of the value', (): void => {
  const steps: Steps = new Steps(7n);
  for (let run: number = 0; run < 20; run++) {
    const native: IntegerFields = {};
    const buf: IntegerFieldsBuf = IntegerFieldsBuf.from(native);
    for (let step: number = 0; step < 100; step++) {
      const field: number = steps.next(10);
      const value: bigint | undefined = steps.next(3) !== 0 ? steps.nextBits() : undefined;
      const small = (bits: number, signed: boolean): number | undefined =>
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
      const message: string = `run: ${run}, step: ${step}`;
      assert.equal(hex(buf.$bytes), hex(IntegerFields.encode(native)), message);
      assert.ok(IntegerFields.equals(buf.$decode(), native), message);
    }
    assert.ok(new IntegerFieldsBuf(buf.$bytes));
  }
});

test("the bytes of a Node Buffer are copied, whose slice doesn't copy", (): void => {
  const encoded: Buffer = Buffer.from(ListFields.encode({ one: Uint8Array.of(1, 2, 3), two: Uint8Array.of(4, 5) }));
  const before: string = hex(encoded);
  const decoded: ListFields = ListFields.decode(encoded);
  decoded.one![0] = 9;
  decoded.two![0] = 9;
  const buf: ListFieldsBuf = new ListFieldsBuf(encoded);
  buf.one = Uint8Array.of(7, 8, 9);
  buf.$encode()[0] = 9;
  assert.equal(hex(encoded), before);
});

test('the values of a field of a variable size move too', (): void => {
  const steps: Steps = new Steps(11n);
  for (let run: number = 0; run < 20; run++) {
    const native: Collections = {};
    const buf: CollectionsBuf = CollectionsBuf.from(native);
    for (let step: number = 0; step < 100; step++) {
      const isPresent: boolean = steps.next(3) !== 0;
      const length: number = steps.next(4);
      switch (steps.next(3)) {
        case 0:
          native.one = buf.one = isPresent
            ? Array.from({ length }, (_: unknown, index: number): number => index)
            : undefined;
          break;
        case 1:
          native.two = buf.two = isPresent
            ? Array.from({ length }, (_: unknown, index: number): string => 'x'.repeat(index))
            : undefined;
          break;
        default:
          native.four = buf.four = isPresent ? [length, length, length] : undefined;
      }
      const message: string = `run: ${run}, step: ${step}`;
      assert.ok(Collections.equals(buf.$decode(), native), message);
      assert.equal(hex(buf.$bytes), hex(Collections.encode(native)), message);
    }
    assert.ok(new CollectionsBuf(buf.$bytes));
  }
});
