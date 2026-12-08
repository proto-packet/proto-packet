/**
 * The checks the tests of the generated code share.
 *
 * @module
 */

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { PacketError } from 'proto-packet';

/**
 * A test vector: a value of a type, as its JSON text & its encoded bytes in hex.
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
 * Gets the generated type with the schema `name`, from the module of its mod path.
 *
 * @param {string} name
 * @returns {Promise<import('proto-packet').Type<unknown>>}
 */
export async function typeOf(name) {
  const dot = name.lastIndexOf('.');
  const path = name.slice(0, dot).replaceAll('.', '/');
  /** @type {Record<string, import('proto-packet').Type<unknown>>} */
  const module = await import(`../src/${path}.js`);
  const type = module[name.slice(dot + 1)];
  assert.ok(type !== undefined, name);
  return type;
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
 * Checks that the `bytes` are the only encoding of their value of the `type`.
 *
 * - The changes are every flipped bit, every shorter prefix & one appended `0` byte.
 * - A change either fails to decode with a `PacketError`, or encodes back to exactly its bytes.
 *
 * @template T
 * @param {import('proto-packet').Type<T>} type
 * @param {Uint8Array} bytes
 */
export function checkOneEncoding(type, bytes) {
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
  for (const changed of changes) {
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
