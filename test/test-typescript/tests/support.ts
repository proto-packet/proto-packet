/**
 * The checks the tests of the generated code share.
 *
 * @module
 */

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { isDeepStrictEqual } from 'node:util';
import {
  Float128,
  type ListView,
  mapList,
  mapMap,
  mapSet,
  type MapView,
  MessageRef,
  type PacketClass,
  PacketError,
  PacketRef,
  type SetView,
  type Type,
  VariantRef,
} from 'proto-packet';

/** A test vector: a value of a type, as its JSON text and its encoded bytes in hex. */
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

/** An invalid test vector: bytes that fail to decode as a type, with the reason. */
export interface InvalidVector {
  /** The schema name of the type. (ex: `numbers.floats.FloatCase`) */
  readonly type: string;

  /** The bytes, in hex. */
  readonly hex: string;

  /** The reason. (ex: `InvalidFloat`) */
  readonly error: string;
}

/** Reads the invalid test vectors that every language shares. */
export function readInvalidVectors(): InvalidVector[] {
  const path: URL = new URL('../../vectors/invalid.jsonl', import.meta.url);
  return readFileSync(path, 'utf8')
    .split('\n')
    .filter((line: string): boolean => line.length > 0)
    .map((line: string): InvalidVector => JSON.parse(line) as InvalidVector);
}

/**
 * A JSON test vector: a text that reads to the encoded bytes, or that isn't read without them.
 *
 * - Without a text, the bytes are of a value that has no JSON.
 */
export interface JsonVector {
  /** The schema name of the type. (ex: `structs.nested.Point`) */
  readonly type: string;

  /** The JSON text. */
  readonly json?: string;

  /** The encoded bytes, in hex. */
  readonly hex?: string;
}

/** Reads the JSON test vectors that every language shares. */
export function readJsonVectors(): JsonVector[] {
  const path: URL = new URL('../../vectors/json.jsonl', import.meta.url);
  return readFileSync(path, 'utf8')
    .split('\n')
    .filter((line: string): boolean => line.length > 0)
    .map((line: string): JsonVector => JSON.parse(line) as JsonVector);
}

/** The TypeScript names of the types that the schema renames, by their schema names. */
const RENAMES: ReadonlyMap<string, string> = new Map([['renames.NodeRef', 'NodeLink']]);

/** Gets the module of the type with the schema `name`, and the name of the type in it. */
async function moduleOf(name: string): Promise<[Record<string, unknown>, string]> {
  const dot: number = name.lastIndexOf('.');
  const path: string = name.slice(0, dot).replaceAll('.', '/');
  const module: Record<string, unknown> = await import(`../src/${path}.ts`);
  return [module, RENAMES.get(name) ?? name.slice(dot + 1)];
}

/** Gets the generated type with the schema `name`, from the module of its mod path. */
export async function typeOf(name: string): Promise<Type<unknown>> {
  const [module, local]: [Record<string, unknown>, string] = await moduleOf(name);
  const type: unknown = module[local];
  assert.ok(type !== undefined, name);
  return type as Type<unknown>;
}

/** A class of the refs of a type. */
export type RefClass = PacketClass<unknown, PacketRef<unknown>>;

/** The classes of the forms of a struct, a message or a variant. */
export interface Forms {
  /** The type. */
  readonly type: Type<unknown>;

  /** The class of its refs. */
  readonly ref: RefClass;

  /** The class of its muts, which only a struct has. */
  readonly mut: RefClass | undefined;

  /** The class of its bufs. */
  readonly buf: RefClass;
}

/** Gets the forms of the generated type with the schema `name`, or `undefined` for an enum. */
export async function formsOf(name: string): Promise<Forms | undefined> {
  const [module, local]: [Record<string, unknown>, string] = await moduleOf(name);
  const ref: unknown = module[`${local}Ref`];
  if (ref === undefined) {
    return undefined;
  }
  return {
    type: module[local] as Type<unknown>,
    ref: ref as RefClass,
    mut: module[`${local}Mut`] as RefClass | undefined,
    buf: module[`${local}Buf`] as RefClass,
  };
}

/** Gets the bytes of the `hex` text. */
export function bytes(hex: string): Uint8Array {
  return Uint8Array.from(Buffer.from(hex, 'hex'));
}

/** Gets the hex text of the `bytes`. */
export function hex(bytes: Uint8Array): string {
  return Buffer.from(bytes).toString('hex');
}

/** Gets the changes of the `bytes`: every flipped bit, every shorter prefix and one appended `0` byte. */
export function changesOf(bytes: Uint8Array): Uint8Array[] {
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
  return changes;
}

/**
 * Checks that the `bytes` are the only encoding of their value of the `type`.
 *
 * - A change either fails to decode with a `PacketError`, or encodes back to exactly its bytes.
 */
export function checkOneEncoding<T>(type: Type<T>, bytes: Uint8Array): void {
  for (const changed of changesOf(bytes)) {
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

/** Gets the names of the properties of the `prototype` and the prototypes above it that have the `accessor`. */
export function propertiesOf(prototype: object, accessor: 'get' | 'set'): string[] {
  const names: Set<string> = new Set();
  for (let at: object | null = prototype; at !== null && at !== PacketRef.prototype; at = Object.getPrototypeOf(at)) {
    for (const [name, descriptor] of Object.entries(Object.getOwnPropertyDescriptors(at))) {
      if (descriptor[accessor] !== undefined && !name.startsWith('$')) {
        names.add(name);
      }
    }
  }
  return [...names].sort();
}

/** The kinds of element setters, by the pattern of their names. */
const KINDS: readonly [RegExp, Kind][] = [
  [/^set(.+)At$/, 'at'],
  [/^set(.+)Entry$/, 'entry'],
  [/^remove(.+)Entry$/, 'removeEntry'],
  [/^add(.+)Element$/, 'add'],
  [/^remove(.+)Element$/, 'remove'],
];

/** The kind of an element setter: of a list or an array, of a map, or of a set. */
export type Kind = 'at' | 'entry' | 'removeEntry' | 'add' | 'remove';

/** An element setter of a form: its name, its kind and the name of its field. */
export type Setter = [string, Kind, string];

/** Gets the element setters of the `prototype` and the prototypes above it. */
export function settersOf(prototype: object): Setter[] {
  const setters: Setter[] = [];
  for (let at: object | null = prototype; at !== null && at !== PacketRef.prototype; at = Object.getPrototypeOf(at)) {
    for (const [name, descriptor] of Object.entries(Object.getOwnPropertyDescriptors(at))) {
      const kind: [RegExp, Kind] | undefined = KINDS.find(([pattern]: [RegExp, Kind]): boolean => pattern.test(name));
      if (typeof descriptor.value === 'function' && kind !== undefined) {
        const field: string = kind[0].exec(name)![1]!;
        setters.push([name, kind[1], field[0]!.toLowerCase() + field.slice(1)]);
      }
    }
  }
  return setters;
}

/** Calls the `method` of the `target` with the `args`, and gets its result. */
export function call(target: unknown, method: string, ...args: unknown[]): unknown {
  return (target as Record<string, (...args: unknown[]) => unknown>)[method]!(...args);
}

/** Gets the key of the `collection` that is deeply equal to the `key`, or `undefined` when it has none. */
export function keyOf(collection: Set<unknown> | Map<unknown, unknown>, key: unknown): unknown {
  return [...collection.keys()].find((other: unknown): boolean => isDeepStrictEqual(other, key));
}

/**
 * Checks that the `view` reads as the `native` value, deeply.
 *
 * - A list is checked by its length, each index from both ends and its iteration.
 * - A set and a map are checked by their iteration and a lookup of each native element or key.
 * - A ref is checked by each of its getters, and its unknown fields or its case.
 */
export function checkView(native: unknown, view: unknown, path: string): void {
  if (native instanceof Uint8Array) {
    assert.ok(view instanceof Uint8Array, path);
    assert.equal(hex(view), hex(native), path);
  } else if (typeof native !== 'object' || native === null) {
    assert.equal(view, native, path);
  } else if (Array.isArray(native)) {
    const list: ListView<unknown> = view as ListView<unknown>;
    assert.equal(list.length, native.length, path);
    assert.equal(list.at(native.length), undefined, path);
    assert.equal(list.at(-native.length - 1), undefined, path);
    const elements: unknown[] = [...list];
    assert.equal(elements.length, native.length, path);
    native.forEach((element: unknown, index: number): void => {
      checkView(element, elements[index], `${path}[${index}]`);
      if (!Array.isArray(view)) {
        checkView(element, list.at(index), `${path}[${index}]`);
        checkView(element, list.at(index - native.length), `${path}[${index - native.length}]`);
      }
    });
  } else if (native instanceof Set) {
    const set: SetView<unknown> = view as SetView<unknown>;
    assert.equal(set.size, native.size, path);
    checkView([...native], [...set], path);
    for (const element of native) {
      assert.ok(set.has(element), path);
    }
  } else if (native instanceof Map) {
    const map: MapView<unknown, unknown> = view as MapView<unknown, unknown>;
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
    const variant: Record<string, unknown> = native as Record<string, unknown>;
    assert.equal(view.case, variant['case'], path);
    if (view.case === null) {
      assert.equal(view.tag, variant['tag'], path);
      checkView(variant['bytes'], view.bytes, `${path}.bytes`);
    } else {
      checkView(variant['value'], view.value, `${path}.${view.case}`);
    }
  } else if (view instanceof PacketRef) {
    const fields: Record<string, unknown> = native as Record<string, unknown>;
    const ref: Record<string, unknown> = view as unknown as Record<string, unknown>;
    for (const name of propertiesOf(Object.getPrototypeOf(view), 'get')) {
      checkView(fields[name], ref[name], `${path}.${name}`);
    }
    if (view instanceof MessageRef) {
      checkView(fields['$unknown'], view.$unknown, `${path}.$unknown`);
    }
  } else {
    const fields: Record<string, unknown> = native as Record<string, unknown>;
    const other: Record<string, unknown> = view as Record<string, unknown>;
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
 */
export function builderOf(value: unknown): unknown {
  if (value instanceof Uint8Array || value instanceof Float128 || typeof value !== 'object' || value === null) {
    return value;
  }
  if (Array.isArray(value)) {
    return value.length === 1 ? [builderOf(value[0])] : mapList(value, builderOf);
  }
  if (value instanceof Set) {
    return mapSet(value, (element: unknown): unknown => element);
  }
  if (value instanceof Map) {
    return mapMap(value, ([key, entry]: [unknown, unknown]): [unknown, unknown] => [key, builderOf(entry)]);
  }
  return Object.fromEntries(
    Object.entries(value).map(([name, field]: [string, unknown]): [string, unknown] => [
      name,
      name === '$unknown' ? field : builderOf(field),
    ]),
  );
}

/**
 * Checks that the `ref` is a form of the `native` value of the `type`, encoded as the `encoded` hex.
 *
 * - It has the bytes, decodes to the value, encodes to the bytes and reads as the value.
 */
export function checkForm(type: Type<unknown>, native: unknown, ref: PacketRef<unknown>, encoded: string): void {
  assert.equal(hex(ref.$bytes), encoded);
  assert.ok(type.equals(ref.$decode(), native), encoded);
  assert.equal(hex(ref.$encode()), encoded);
  checkView(native, ref, encoded);
}
