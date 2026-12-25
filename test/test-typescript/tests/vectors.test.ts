import assert from 'node:assert/strict';
import { test } from 'node:test';
import { PacketError, type Type } from 'proto-packet';
import {
  bytes,
  checkOneEncoding,
  type Forms,
  formsOf,
  hex,
  type InvalidVector,
  type JsonVector,
  readInvalidVectors,
  readJsonVectors,
  readVectors,
  throwsReason,
  typeOf,
  type Vector,
} from './support.ts';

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

test('every invalid vector fails to decode with its reason, as each form too', async (): Promise<void> => {
  const invalid: InvalidVector[] = readInvalidVectors();
  assert.ok(invalid.length > 0);
  for (const vector of invalid) {
    const encoded: Uint8Array = bytes(vector.hex);
    const forms: Forms | undefined = await formsOf(vector.type);
    assert.ok(forms !== undefined, vector.type);
    throwsReason(() => forms.type.decode(encoded), vector.error);
    throwsReason(() => new forms.ref(encoded), vector.error);
    throwsReason(() => new forms.buf(encoded), vector.error);
  }
});

test('the text of every JSON vector reads to its bytes, or one is missing', async (): Promise<void> => {
  const texts: JsonVector[] = readJsonVectors();
  assert.ok(texts.length > 0);
  for (const vector of texts) {
    const type: Type<unknown> = await typeOf(vector.type);
    const message: string = `${vector.type} ${vector.json}`;
    if (vector.json === undefined) {
      const value: unknown = type.decode(bytes(vector.hex ?? ''));
      throwsReason(() => type.toJson(value), 'TooLarge');
    } else if (vector.hex === undefined) {
      const json: string = vector.json;
      assert.throws(() => type.fromJson(json), PacketError, message);
    } else {
      assert.equal(hex(type.encode(type.fromJson(vector.json))), vector.hex, message);
    }
  }
});
