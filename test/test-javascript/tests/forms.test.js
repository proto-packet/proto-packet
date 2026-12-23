import assert from 'node:assert/strict';
import { test } from 'node:test';
import { PacketError } from 'proto-packet';
import { builderOf, bytes, changesOf, checkForm, formsOf, hex, propertiesOf, readVectors } from './support.js';

const vectors = readVectors();

/**
 * Gets the classes of the forms that are made from bytes: the refs, the muts of a struct and the bufs.
 *
 * @param {import('./support.js').Forms} forms
 * @returns {import('./support.js').RefClass[]}
 */
function classesOf(forms) {
  return forms.mut === undefined ? [forms.ref, forms.buf] : [forms.ref, forms.mut, forms.buf];
}

/**
 * Gets the encodings of the vectors, by the schema names of their types.
 *
 * @returns {Map<string, Uint8Array[]>}
 */
function encodingsByType() {
  /** @type {Map<string, Uint8Array[]>} */
  const encodings = new Map();
  for (const vector of vectors) {
    const list = encodings.get(vector.type) ?? [];
    list.push(bytes(vector.hex));
    encodings.set(vector.type, list);
  }
  return encodings;
}

test('every vector has a ref, a mut & a buf that read & encode as its value', async (t) => {
  let count = 0;
  for (const vector of vectors) {
    const forms = await formsOf(vector.type);
    if (forms === undefined) {
      continue;
    }
    count++;
    const encoded = bytes(vector.hex);
    const native = forms.type.decode(encoded);
    const builder = /** @type {import('proto-packet').Build<unknown>} */ (builderOf(native));
    assert.equal(hex(forms.type.encode(builder)), vector.hex, vector.type);
    for (const form of classesOf(forms)) {
      const made = new form(encoded);
      checkForm(forms.type, native, made, vector.hex);
      checkForm(
        forms.type,
        native,
        form.from(/** @type {import('proto-packet').Build<unknown>} */ (native)),
        vector.hex,
      );
      checkForm(forms.type, native, form.from(builder), vector.hex);
      checkForm(forms.type, native, form.from(made), vector.hex);
      checkForm(forms.type, native, forms.ref.from(made), vector.hex);
    }

    // a ref reads the caller's bytes, and a buf owns a copy of them
    assert.equal(new forms.ref(encoded).$bytes.buffer, encoded.buffer);
    assert.notEqual(new forms.buf(encoded).$bytes.buffer, encoded.buffer);
  }
  assert.ok(count > 0);
  t.diagnostic(`${count} vectors`);
});

test('a ref & a buf are made of exactly the bytes that decode', async (t) => {
  let count = 0;
  for (const vector of vectors) {
    const forms = await formsOf(vector.type);
    if (forms === undefined) {
      continue;
    }
    for (const changed of changesOf(bytes(vector.hex))) {
      count++;
      /** @type {unknown} */
      let decoded;
      try {
        decoded = forms.type.decode(changed);
      } catch (error) {
        assert.ok(error instanceof PacketError, String(error));
        for (const form of classesOf(forms)) {
          assert.throws(() => new form(changed), PacketError, `${vector.type} ${hex(changed)}`);
        }
        continue;
      }
      for (const form of classesOf(forms)) {
        checkForm(forms.type, decoded, new form(changed), hex(changed));
      }
    }
  }
  t.diagnostic(`${count} changes`);
});

test('a buf sets each field to the field of another vector of its type', async (t) => {
  let count = 0;
  for (const [name, encodings] of encodingsByType()) {
    const forms = await formsOf(name);
    if (forms === undefined) {
      continue;
    }
    const setters = propertiesOf(forms.buf.prototype, 'set');
    for (const from of encodings) {
      for (const to of encodings) {
        if (from === to) {
          continue;
        }
        count++;
        const target = /** @type {Record<string, unknown>} */ (forms.type.decode(to));
        if (setters.length === 0) {
          // a variant is set as a whole
          const buf = /** @type {import('proto-packet').VariantBuf<unknown>} */ (new forms.buf(from));
          buf.$set(/** @type {import('proto-packet').Build<unknown>} */ (target));
          checkForm(forms.type, target, buf, hex(to));
          buf.$set(/** @type {import('proto-packet').Build<unknown>} */ (builderOf(forms.type.decode(from))));
          checkForm(forms.type, forms.type.decode(from), buf, hex(from));
          continue;
        }

        // the fields are set in both orders, as native values and as builders
        for (const order of [setters, setters.toReversed()]) {
          const native = /** @type {Record<string, unknown>} */ (forms.type.decode(from));
          const buf = new forms.buf(from);
          for (const field of order) {
            native[field] = target[field];
            /** @type {Record<string, unknown>} */ (/** @type {unknown} */ (buf))[field] =
              order === setters ? target[field] : builderOf(target[field]);
            checkForm(forms.type, native, buf, hex(forms.type.encode(native)));
          }
          assert.ok(forms.type.equals({ ...native, $unknown: undefined }, { ...target, $unknown: undefined }), name);
        }
      }
    }
  }
  t.diagnostic(`${count} pairs`);
});

test("a mut sets each fixed-size field in the caller's bytes", async (t) => {
  let count = 0;
  for (const [name, encodings] of encodingsByType()) {
    const forms = await formsOf(name);
    if (forms?.mut === undefined) {
      continue;
    }
    const setters = propertiesOf(forms.mut.prototype, 'set');
    for (const from of encodings) {
      for (const to of encodings) {
        count++;
        const target = /** @type {Record<string, unknown>} */ (forms.type.decode(to));
        const native = /** @type {Record<string, unknown>} */ (forms.type.decode(from));
        const caller = from.slice();
        const mut = new forms.mut(caller);
        for (const field of setters) {
          native[field] = target[field];
          /** @type {Record<string, unknown>} */ (/** @type {unknown} */ (mut))[field] = target[field];
          const encoded = hex(forms.type.encode(native));
          assert.equal(hex(caller), encoded, `${name}.${field}`);
          checkForm(forms.type, native, mut, encoded);
        }
      }
    }
  }
  t.diagnostic(`${count} pairs`);
});
