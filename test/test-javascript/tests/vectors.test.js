import assert from 'node:assert/strict';
import { test } from 'node:test';
import { PacketError } from 'proto-packet';
import {
  bytes,
  checkOneEncoding,
  formsOf,
  hex,
  readInvalidVectors,
  readJsonVectors,
  readVectors,
  throwsReason,
  typeOf,
} from './support.js';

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

test('every invalid vector fails to decode with its reason, as each form too', async () => {
  const invalid = readInvalidVectors();
  assert.ok(invalid.length > 0);
  for (const vector of invalid) {
    const encoded = bytes(vector.hex);
    const forms = await formsOf(vector.type);
    assert.ok(forms !== undefined, vector.type);
    throwsReason(() => forms.type.decode(encoded), vector.error);
    throwsReason(() => new forms.ref(encoded), vector.error);
    throwsReason(() => new forms.buf(encoded), vector.error);
  }
});

test('the text of every JSON vector reads to its bytes, or one is missing', async () => {
  const texts = readJsonVectors();
  assert.ok(texts.length > 0);
  for (const vector of texts) {
    const type = await typeOf(vector.type);
    const message = `${vector.type} ${vector.json}`;
    if (vector.json === undefined) {
      const value = type.decode(bytes(vector.hex ?? ''));
      throwsReason(() => type.toJson(value), 'TooLarge');
    } else if (vector.hex === undefined) {
      const json = vector.json;
      assert.throws(() => type.fromJson(json), PacketError, message);
    } else {
      assert.equal(hex(type.encode(type.fromJson(vector.json))), vector.hex, message);
    }
  }
});
