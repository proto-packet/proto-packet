import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Type } from 'proto-packet';
import { bytes, checkOneEncoding, hex, readVectors, typeOf, type Vector } from './support.ts';

const vectors: Vector[] = readVectors();

test('every vector decodes to its JSON & encodes back to its bytes', async (): Promise<void> => {
  assert.ok(vectors.length > 0);
  for (const vector of vectors) {
    const type: Type<unknown> = await typeOf(vector.type);
    const message: string = `${vector.type} ${vector.json}`;
    const value: unknown = type.decode(bytes(vector.hex));
    assert.equal(type.toJson(value), vector.json, message);
    assert.equal(hex(type.encode(value)), vector.hex, message);
    assert.equal(hex(type.encode(type.fromJson(vector.json))), vector.hex, message);
  }
});

test('every vector is the only encoding of its value', async (): Promise<void> => {
  for (const vector of vectors) {
    checkOneEncoding(await typeOf(vector.type), bytes(vector.hex));
  }
});
