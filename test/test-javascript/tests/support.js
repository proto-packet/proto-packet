/**
 * The checks the tests of the generated code share.
 *
 * @module
 */

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { Float128, mapList, mapMap, mapSet, MessageRef, PacketError, PacketRef, VariantRef } from 'proto-packet';

/**
 * A test vector: a value of a type, as its JSON text and its encoded bytes in hex.
 *
 * @typedef {{ type: string, json: string, hex: string }} Vector
 */

/**
 * Reads the test vectors that every language shares.
 *
 * @returns {Vector[]}
 */
export function readVectors() {
  const path = new URL('../../vectors/encodings.jsonl', import.meta.url);
  return readFileSync(path, 'utf8')
    .split('\n')
    .filter((line) => line.length > 0)
    .map((line) => /** @type {Vector} */ (JSON.parse(line)));
}

/**
 * An invalid test vector: bytes in hex that fail to decode as a type, with the reason.
 *
 * @typedef {{ type: string, hex: string, error: string }} InvalidVector
 */

/**
 * Reads the invalid test vectors that every language shares.
 *
 * @returns {InvalidVector[]}
 */
export function readInvalidVectors() {
  const path = new URL('../../vectors/invalid.jsonl', import.meta.url);
  return readFileSync(path, 'utf8')
    .split('\n')
    .filter((line) => line.length > 0)
    .map((line) => /** @type {InvalidVector} */ (JSON.parse(line)));
}

/**
 * A JSON test vector: a text that reads to the encoded bytes in hex, or that isn't read without them.
 *
 * - Without a text, the bytes are of a value that has no JSON.
 *
 * @typedef {{ type: string, json?: string, hex?: string }} JsonVector
 */

/**
 * Reads the JSON test vectors that every language shares.
 *
 * @returns {JsonVector[]}
 */
export function readJsonVectors() {
  const path = new URL('../../vectors/json.jsonl', import.meta.url);
  return readFileSync(path, 'utf8')
    .split('\n')
    .filter((line) => line.length > 0)
    .map((line) => /** @type {JsonVector} */ (JSON.parse(line)));
}

/**
 * The JavaScript names of the types that the schema renames, by their schema names.
 *
 * @type {ReadonlyMap<string, string>}
 */
const RENAMES = new Map([['renames.NodeRef', 'NodeLink']]);

/**
 * Gets the module of the type with the schema `name`, and the name of the type in it.
 *
 * @param {string} name
 * @returns {Promise<[Record<string, unknown>, string]>}
 */
async function moduleOf(name) {
  const dot = name.lastIndexOf('.');
  const path = name.slice(0, dot).replaceAll('.', '/');
  /** @type {Record<string, unknown>} */
  const module = await import(`../src/${path}.js`);
  return [module, RENAMES.get(name) ?? name.slice(dot + 1)];
}

/**
 * Gets the generated type with the schema `name`, from the module of its mod path.
 *
 * @param {string} name
 * @returns {Promise<import('proto-packet').Type<unknown>>}
 */
export async function typeOf(name) {
  const [module, local] = await moduleOf(name);
  const type = module[local];
  assert.ok(type !== undefined, name);
  return /** @type {import('proto-packet').Type<unknown>} */ (type);
}

/**
 * A class of the refs of a type.
 *
 * @typedef {import('proto-packet').PacketClass<unknown, PacketRef<unknown>>} RefClass
 */

/**
 * The classes of the forms of a struct, a message or a variant: its refs, its muts (a struct's only) and its bufs.
 *
 * @typedef {{ type: import('proto-packet').Type<unknown>, ref: RefClass, mut: RefClass | undefined, buf: RefClass }} Forms
 */

/**
 * Gets the forms of the generated type with the schema `name`, or `undefined` for an enum.
 *
 * @param {string} name
 * @returns {Promise<Forms | undefined>}
 */
export async function formsOf(name) {
  const [module, local] = await moduleOf(name);
  const ref = module[`${local}Ref`];
  if (ref === undefined) {
    return undefined;
  }
  return {
    type: /** @type {import('proto-packet').Type<unknown>} */ (module[local]),
    ref: /** @type {RefClass} */ (ref),
    mut: /** @type {RefClass | undefined} */ (module[`${local}Mut`]),
    buf: /** @type {RefClass} */ (module[`${local}Buf`]),
  };
}

/**
 * Gets the bytes of the `hex` text.
 *
 * @param {string} hex
 * @returns {Uint8Array}
 */
export function bytes(hex) {
  return Uint8Array.from(Buffer.from(hex, 'hex'));
}

/**
 * Gets the hex text of the `bytes`.
 *
 * @param {Uint8Array} bytes
 * @returns {string}
 */
export function hex(bytes) {
  return Buffer.from(bytes).toString('hex');
}

/**
 * Gets the changes of the `bytes`: every flipped bit, every shorter prefix and one appended `0` byte.
 *
 * @param {Uint8Array} bytes
 * @returns {Uint8Array[]}
 */
export function changesOf(bytes) {
  /** @type {Uint8Array[]} */
  const changes = [];
  for (let offset = 0; offset < bytes.length; offset++) {
    for (let bit = 0; bit < 8; bit++) {
      const changed = bytes.slice();
      changed[offset] = /** @type {number} */ (changed[offset]) ^ (1 << bit);
      changes.push(changed);
    }
    changes.push(bytes.slice(0, offset));
  }
  changes.push(Uint8Array.of(...bytes, 0));
  return changes;
}

/**
 * Checks that the `bytes` are the only encoding of their value of the `type`.
 *
 * - A change either fails to decode with a `PacketError`, or encodes back to exactly its bytes.
 *
 * @template T
 * @param {import('proto-packet').Type<T>} type
 * @param {Uint8Array} bytes
 */
export function checkOneEncoding(type, bytes) {
  for (const changed of changesOf(bytes)) {
    /** @type {T} */
    let decoded;
    try {
      decoded = type.decode(changed);
    } catch (error) {
      assert.ok(error instanceof PacketError, String(error));
      continue;
    }
    assert.equal(hex(type.encode(decoded)), hex(changed));
  }
}

/**
 * Checks that the `action` fails with a [PacketError] of the `reason`.
 *
 * @param {() => unknown} action
 * @param {string} reason
 */
export function throwsReason(action, reason) {
  assert.throws(action, (error) => {
    assert.ok(error instanceof PacketError, String(error));
    assert.equal(error.reason, reason, error.message);
    return true;
  });
}

/**
 * Gets the names of the properties of the `prototype` and the prototypes above it that have the `accessor`.
 *
 * @param {object} prototype
 * @param {'get' | 'set'} accessor
 * @returns {string[]}
 */
export function propertiesOf(prototype, accessor) {
  /** @type {Set<string>} */
  const names = new Set();
  for (let at = prototype; at !== null && at !== PacketRef.prototype; at = Object.getPrototypeOf(at)) {
    for (const [name, descriptor] of Object.entries(Object.getOwnPropertyDescriptors(at))) {
      if (descriptor[accessor] !== undefined && !name.startsWith('$')) {
        names.add(name);
      }
    }
  }
  return [...names].sort();
}

/**
 * Checks that the `view` reads as the `native` value, deeply.
 *
 * - A list is checked by its length, each index from both ends and its iteration.
 * - A set and a map are checked by their iteration and a lookup of each native element or key.
 * - A ref is checked by each of its getters, and its unknown fields or its case.
 *
 * @param {unknown} native
 * @param {unknown} view
 * @param {string} path
 */
export function checkView(native, view, path) {
  if (native instanceof Uint8Array) {
    assert.ok(view instanceof Uint8Array, path);
    assert.equal(hex(view), hex(native), path);
  } else if (typeof native !== 'object' || native === null) {
    assert.equal(view, native, path);
  } else if (Array.isArray(native)) {
    const list = /** @type {import('proto-packet').ListView<unknown>} */ (view);
    assert.equal(list.length, native.length, path);
    assert.equal(list.at(native.length), undefined, path);
    assert.equal(list.at(-native.length - 1), undefined, path);
    const elements = [...list];
    assert.equal(elements.length, native.length, path);
    native.forEach((element, index) => {
      checkView(element, elements[index], `${path}[${index}]`);
      if (!Array.isArray(view)) {
        checkView(element, list.at(index), `${path}[${index}]`);
        checkView(element, list.at(index - native.length), `${path}[${index - native.length}]`);
      }
    });
  } else if (native instanceof Set) {
    const set = /** @type {import('proto-packet').SetView<unknown>} */ (view);
    assert.equal(set.size, native.size, path);
    checkView([...native], [...set], path);
    for (const element of native) {
      assert.ok(set.has(element), path);
    }
  } else if (native instanceof Map) {
    const map = /** @type {import('proto-packet').MapView<unknown, unknown>} */ (view);
    assert.equal(map.size, native.size, path);
    checkView([...native.keys()], [...map.keys()], `${path}.keys`);
    checkView([...native.values()], [...map.values()], `${path}.values`);
    checkView([...native.entries()], [...map.entries()], `${path}.entries`);
    checkView([...native], [...map], path);
    for (const [key, value] of native) {
      assert.ok(map.has(key), path);
      checkView(value, map.get(key), `${path}.get`);
    }
  } else if (view instanceof VariantRef) {
    const variant = /** @type {Record<string, unknown>} */ (native);
    assert.equal(view.case, variant['case'], path);
    if (view.case === null) {
      assert.equal(view.tag, variant['tag'], path);
      checkView(variant['bytes'], view.bytes, `${path}.bytes`);
    } else {
      checkView(variant['value'], view.value, `${path}.${view.case}`);
    }
  } else if (view instanceof PacketRef) {
    const fields = /** @type {Record<string, unknown>} */ (native);
    const ref = /** @type {Record<string, unknown>} */ (/** @type {unknown} */ (view));
    for (const name of propertiesOf(Object.getPrototypeOf(view), 'get')) {
      checkView(fields[name], ref[name], `${path}.${name}`);
    }
    if (view instanceof MessageRef) {
      checkView(fields['$unknown'], view.$unknown, `${path}.$unknown`);
    }
  } else {
    const fields = /** @type {Record<string, unknown>} */ (native);
    const other = /** @type {Record<string, unknown>} */ (view);
    for (const name of new Set([...Object.keys(fields), ...Object.keys(other)])) {
      checkView(fields[name], other[name], `${path}.${name}`);
    }
  }
}

/**
 * Gets a builder of the `value`, with each list, set and map of it mapped from itself.
 *
 * - A list of one element stays a list, since an option of an option is a list of one element too.
 * - The unknown fields of a message and a `Float128` stay as they are.
 *
 * @param {unknown} value
 * @returns {unknown}
 */
export function builderOf(value) {
  if (value instanceof Uint8Array || value instanceof Float128 || typeof value !== 'object' || value === null) {
    return value;
  }
  if (Array.isArray(value)) {
    return value.length === 1 ? [builderOf(value[0])] : mapList(value, builderOf);
  }
  if (value instanceof Set) {
    return mapSet(value, (element) => element);
  }
  if (value instanceof Map) {
    return mapMap(value, ([key, entry]) => [key, builderOf(entry)]);
  }
  return Object.fromEntries(
    Object.entries(value).map(([name, field]) => [name, name === '$unknown' ? field : builderOf(field)]),
  );
}

/**
 * Checks that the `ref` is a form of the `native` value of the `type`, encoded as the `encoded` hex.
 *
 * - It has the bytes, decodes to the value, encodes to the bytes and reads as the value.
 *
 * @param {import('proto-packet').Type<unknown>} type
 * @param {unknown} native
 * @param {PacketRef<unknown>} ref
 * @param {string} encoded
 */
export function checkForm(type, native, ref, encoded) {
  assert.equal(hex(ref.$bytes), encoded);
  assert.ok(type.equals(ref.$decode(), native), encoded);
  assert.equal(hex(ref.$encode()), encoded);
  checkView(native, ref, encoded);
}
