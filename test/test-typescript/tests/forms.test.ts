import assert from 'node:assert/strict';
import { test, type TestContext } from 'node:test';
import { type Build, PacketError, type PacketRef, type VariantBuf } from 'proto-packet';
import {
  builderOf,
  bytes,
  changesOf,
  checkForm,
  type Forms,
  formsOf,
  hex,
  propertiesOf,
  readVectors,
  type RefClass,
  type Vector,
} from './support.ts';

const vectors: Vector[] = readVectors();

/** Gets the classes of the forms that are made from bytes: the refs, the muts of a struct & the bufs. */
function classesOf(forms: Forms): RefClass[] {
  return forms.mut === undefined ? [forms.ref, forms.buf] : [forms.ref, forms.mut, forms.buf];
}

/** Gets the encodings of the vectors, by the schema names of their types. */
function encodingsByType(): Map<string, Uint8Array[]> {
  const encodings: Map<string, Uint8Array[]> = new Map();
  for (const vector of vectors) {
    const list: Uint8Array[] = encodings.get(vector.type) ?? [];
    list.push(bytes(vector.hex));
    encodings.set(vector.type, list);
  }
  return encodings;
}

test('every vector has a ref, a mut & a buf that read & encode as its value', async (t: TestContext): Promise<void> => {
  let count: number = 0;
  for (const vector of vectors) {
    const forms: Forms | undefined = await formsOf(vector.type);
    if (forms === undefined) {
      continue;
    }
    count++;
    const encoded: Uint8Array = bytes(vector.hex);
    const native: unknown = forms.type.decode(encoded);
    const builder: Build<unknown> = builderOf(native) as Build<unknown>;
    assert.equal(hex(forms.type.encode(builder)), vector.hex, vector.type);
    for (const form of classesOf(forms)) {
      const made: PacketRef<unknown> = new form(encoded);
      checkForm(forms.type, native, made, vector.hex);
      checkForm(forms.type, native, form.from(native as Build<unknown>), vector.hex);
      checkForm(forms.type, native, form.from(builder), vector.hex);
      checkForm(forms.type, native, form.from(made), vector.hex);
      checkForm(forms.type, native, forms.ref.from(made), vector.hex);
    }

    // a ref reads the caller's bytes, & a buf owns a copy of them
    assert.equal(new forms.ref(encoded).$bytes.buffer, encoded.buffer);
    assert.notEqual(new forms.buf(encoded).$bytes.buffer, encoded.buffer);
  }
  assert.ok(count > 0);
  t.diagnostic(`${count} vectors`);
});

test('a ref & a buf are made of exactly the bytes that decode', async (t: TestContext): Promise<void> => {
  let count: number = 0;
  for (const vector of vectors) {
    const forms: Forms | undefined = await formsOf(vector.type);
    if (forms === undefined) {
      continue;
    }
    for (const changed of changesOf(bytes(vector.hex))) {
      count++;
      let decoded: unknown;
      try {
        decoded = forms.type.decode(changed);
      } catch (error: unknown) {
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

test('a buf sets each field to the field of another vector of its type', async (t: TestContext): Promise<void> => {
  let count: number = 0;
  for (const [name, encodings] of encodingsByType()) {
    const forms: Forms | undefined = await formsOf(name);
    if (forms === undefined) {
      continue;
    }
    const setters: string[] = propertiesOf(forms.buf.prototype, 'set');
    for (const from of encodings) {
      for (const to of encodings) {
        if (from === to) {
          continue;
        }
        count++;
        const target: Record<string, unknown> = forms.type.decode(to) as Record<string, unknown>;
        if (setters.length === 0) {
          // a variant is set as a whole
          const buf: VariantBuf<unknown> = new forms.buf(from) as VariantBuf<unknown>;
          buf.$set(target as Build<unknown>);
          checkForm(forms.type, target, buf, hex(to));
          buf.$set(builderOf(forms.type.decode(from)) as Build<unknown>);
          checkForm(forms.type, forms.type.decode(from), buf, hex(from));
          continue;
        }

        // the fields are set in both orders, as native values & as builders
        for (const order of [setters, setters.toReversed()]) {
          const native: Record<string, unknown> = forms.type.decode(from) as Record<string, unknown>;
          const buf: PacketRef<unknown> = new forms.buf(from);
          for (const field of order) {
            native[field] = target[field];
            (buf as unknown as Record<string, unknown>)[field] =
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

test("a mut sets each fixed-size field in the caller's bytes", async (t: TestContext): Promise<void> => {
  let count: number = 0;
  for (const [name, encodings] of encodingsByType()) {
    const forms: Forms | undefined = await formsOf(name);
    if (forms?.mut === undefined) {
      continue;
    }
    const setters: string[] = propertiesOf(forms.mut.prototype, 'set');
    for (const from of encodings) {
      for (const to of encodings) {
        count++;
        const target: Record<string, unknown> = forms.type.decode(to) as Record<string, unknown>;
        const native: Record<string, unknown> = forms.type.decode(from) as Record<string, unknown>;
        const caller: Uint8Array = from.slice();
        const mut: PacketRef<unknown> = new forms.mut(caller);
        for (const field of setters) {
          native[field] = target[field];
          (mut as unknown as Record<string, unknown>)[field] = target[field];
          const encoded: string = hex(forms.type.encode(native));
          assert.equal(hex(caller), encoded, `${name}.${field}`);
          checkForm(forms.type, native, mut, encoded);
        }
      }
    }
  }
  t.diagnostic(`${count} pairs`);
});
