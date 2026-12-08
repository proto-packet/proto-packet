import assert from 'node:assert/strict';
import { test } from 'node:test';
import { bytes, checkOneEncoding, hex, readVectors, typeOf } from './support.js';

const vectors = readVectors();

test('every vector decodes to its JSON & encodes back to its bytes', async () => {
  assert.ok(vectors.length > 0);
  for (const vector of vectors) {
    const type = await typeOf(vector.type);
    const message = `${vector.type} ${vector.json}`;
    const value = type.decode(bytes(vector.hex));
    assert.equal(type.toJson(value), vector.json, message);
    assert.equal(hex(type.encode(value)), vector.hex, message);
    assert.equal(hex(type.encode(type.fromJson(vector.json))), vector.hex, message);
  }
});

test('every vector is the only encoding of its value', async () => {
  for (const vector of vectors) {
    checkOneEncoding(await typeOf(vector.type), bytes(vector.hex));
  }
});
