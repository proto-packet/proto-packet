/**
 * The checks the tests of the generated code share.
 *
 * @module
 */

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { PacketError, type Type } from 'proto-packet';

/** A test vector: a value of a type, as its JSON text & its encoded bytes in hex. */
export interface Vector {
  /** The schema name of the type. (ex: `structs.fields.Point`) */
  readonly type: string;

  /** The JSON text. */
  readonly json: string;

  /** The encoded bytes, in hex. */
  readonly hex: string;
}

/** Reads the test vectors that every language shares. */
export function readVectors(): Vector[] {
  const path: URL = new URL('../../vectors/encodings.jsonl', import.meta.url);
  return readFileSync(path, 'utf8')
    .split('\n')
    .filter((line: string): boolean => line.length > 0)
    .map((line: string): Vector => JSON.parse(line) as Vector);
}

/** Gets the generated type with the schema `name`, from the module of its mod path. */
export async function typeOf(name: string): Promise<Type<unknown>> {
  const dot: number = name.lastIndexOf('.');
  const path: string = name.slice(0, dot).replaceAll('.', '/');
  const module: Record<string, Type<unknown>> = await import(`../src/${path}.ts`);
  const type: Type<unknown> | undefined = module[name.slice(dot + 1)];
  assert.ok(type !== undefined, name);
  return type;
}

/** Gets the bytes of the `hex` text. */
export function bytes(hex: string): Uint8Array {
  return Uint8Array.from(Buffer.from(hex, 'hex'));
}

/** Gets the hex text of the `bytes`. */
export function hex(bytes: Uint8Array): string {
  return Buffer.from(bytes).toString('hex');
}

/**
 * Checks that the `bytes` are the only encoding of their value of the `type`.
 *
 * - The changes are every flipped bit, every shorter prefix & one appended `0` byte.
 * - A change either fails to decode with a `PacketError`, or encodes back to exactly its bytes.
 */
export function checkOneEncoding<T>(type: Type<T>, bytes: Uint8Array): void {
  const changes: Uint8Array[] = [];
  for (let offset: number = 0; offset < bytes.length; offset++) {
    for (let bit: number = 0; bit < 8; bit++) {
      const changed: Uint8Array = bytes.slice();
      changed[offset]! ^= 1 << bit;
      changes.push(changed);
    }
    changes.push(bytes.slice(0, offset));
  }
  changes.push(Uint8Array.of(...bytes, 0));
  for (const changed of changes) {
    let decoded: T;
    try {
      decoded = type.decode(changed);
    } catch (error: unknown) {
      assert.ok(error instanceof PacketError, String(error));
      continue;
    }
    assert.equal(hex(type.encode(decoded)), hex(changed));
  }
}

/** Checks that the `action` fails with a [PacketError] of the `reason`. */
export function throwsReason(action: () => unknown, reason: string): void {
  assert.throws(action, (error: unknown): boolean => {
    assert.ok(error instanceof PacketError, String(error));
    assert.equal(error.reason, reason, error.message);
    return true;
  });
}
