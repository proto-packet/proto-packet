/**
 * The edits of the lists, arrays, sets and maps of a buf, which set one element or one entry of a field.
 *
 * - An edit gets the encoding of a field with one element changed, from the encoding of the field.
 * - The other elements are copied as they are encoded, and never decoded.
 * - The elements of a set and the keys of a map are found by a binary search, since they are in order.
 * - A field is of a value that nothing holds, so a new element has a level less than the most.
 *
 * @module
 */

import type { Build } from './build.ts';
import type { Codec } from './codec.ts';
import {
  ArrayCodec,
  arrayView,
  ListCodec,
  listView,
  MapCodec,
  SetCodec,
  writeArray,
  writeList,
  type Writes,
} from './collections.ts';
import { invalid, invalidValue, PacketError } from './error.ts';
import { MAX_LEVELS, Reader } from './reader.ts';
import { type EncodedList, search } from './views.ts';
import { Writer } from './writer.ts';

/**
 * An edit of a field: gets the encoding of the changed field, or `undefined` when the field doesn't change.
 *
 * - The encoding of an absent field is `undefined`.
 */
export type Edit = (bytes: Uint8Array | undefined) => Uint8Array | undefined;

/** A value of the type `T` that an edit takes: a native value or a builder. */
type Built<T> = NoInfer<T | Build<T>>;

/** The levels of a field of a value that nothing holds. */
const FIELD_LEVELS: number = MAX_LEVELS - 1;

/** No bytes, which an absent list, set or map is. */
const EMPTY: Uint8Array = new Uint8Array();

/** An element that is written again as it is encoded. */
class Encoded {
  /** The encoded bytes. */
  readonly bytes: Uint8Array;

  /** Creates a new element of the encoded `bytes`. */
  constructor(bytes: Uint8Array) {
    this.bytes = bytes;
  }
}

/** An element that is written again: its encoding, a bit, or a new value of the type `T`. */
type Item<T> = T | Encoded;

/** Gets the writes of the elements of the `codec`, which write an encoded element as its bytes. */
function edited<T>(codec: Codec<T>): Writes<Item<T>> {
  return {
    size: codec.size,
    kind: codec.kind,
    write(w: Writer, value: Item<T>, levels: number): void {
      if (value instanceof Encoded) {
        w.raw(value.bytes);
      } else {
        codec.write(w, value, levels);
      }
    },
  };
}

/** Gets the elements of the `list` of the `codec` to write again: their encodings, or their bits. */
function itemsOf<T>(codec: Codec<T>, list: EncodedList<unknown>): Item<T>[] {
  const items: Item<T>[] = new Array<Item<T>>(list.length);
  for (let index: number = 0; index < list.length; index++) {
    items[index] = codec.kind === 'bool' ? (list.at(index) as T) : new Encoded(list.encoded(index));
  }
  return items;
}

/** Gets the reader of the `bytes` of a field, which are no bytes when it is absent. */
function readerOf(bytes: Uint8Array | undefined): Reader {
  return new Reader(bytes ?? EMPTY);
}

/**
 * Encodes the `key` of a map or the element of a set with the `codec`, to find it and to write it.
 *
 * - Gets the encoding and the value it decodes to, which is native even when the `key` is a builder.
 */
function encodeKey<T>(codec: Codec<T>, key: Built<T>): [Item<T>, T] {
  const w: Writer = new Writer(codec.size > 0 ? codec.size : 16);
  codec.write(w, key as T, FIELD_LEVELS);
  const bytes: Uint8Array = w.finish();
  const value: T = codec.read(new Reader(bytes), 0, bytes.length, MAX_LEVELS);
  return [codec.kind === 'bool' ? value : new Encoded(bytes), value];
}

/** Encodes the `key` like {@link encodeKey}, or gets `undefined` when it isn't a value of the type. */
function tryEncodeKey<T>(codec: Codec<T>, key: Built<T>): [Item<T>, T] | undefined {
  try {
    return encodeKey(codec, key);
  } catch (error: unknown) {
    if (error instanceof PacketError) {
      return undefined;
    }
    throw error;
  }
}

/** Writes the `items` of the `codec` as a list, or as an array when it `isArray`. */
function written<T>(codec: Codec<T>, items: Item<T>[], isArray: boolean, capacity: number): Uint8Array {
  const w: Writer = new Writer(capacity + 16);
  if (isArray) {
    writeArray(w, edited(codec), items.length, items, FIELD_LEVELS);
  } else {
    writeList(w, edited(codec), items.length, items, FIELD_LEVELS);
  }
  w.checkLen(0);
  return w.finish();
}

/** Writes the `keys` and the `values` of the codecs as a map. */
function writtenMap<K, V>(
  codecs: [Codec<K>, Codec<V>],
  keys: Item<K>[],
  values: Item<V>[],
  capacity: number,
): Uint8Array {
  const w: Writer = new Writer(capacity + 16);
  if (keys.length > 0) {
    const start: number = w.reserve(4);
    writeList(w, edited(codecs[0]), keys.length, keys, FIELD_LEVELS);
    w.setEnd(start, start);
    writeArray(w, edited(codecs[1]), values.length, values, FIELD_LEVELS);
  }
  w.checkLen(0);
  return w.finish();
}

/** Checks the `index` is of one of the `count` of elements. */
function checkIndex(index: number, count: number): void {
  if (!(Number.isInteger(index) && index >= 0 && index < count)) {
    throw invalid('IndexOutOfRange');
  }
}

/**
 * Gets the edit of a list or an array of the `codec`, which sets the element at the `index` to the `value`.
 *
 * - An `index` past the last element fails with `IndexOutOfRange`, and so does any `index` of an absent array.
 * - An absent list is empty.
 */
export function listWithElement<T>(codec: Codec<T[], unknown>, index: number, value: Built<T>): Edit {
  return (bytes: Uint8Array | undefined): Uint8Array => {
    let element: Codec<T>;
    let list: EncodedList<unknown>;
    if (codec instanceof ArrayCodec) {
      if (bytes === undefined) {
        throw invalid('IndexOutOfRange');
      }
      element = (codec as ArrayCodec<T, unknown>).element;
      list = arrayView(element, codec.len, readerOf(bytes), 0, bytes.length);
    } else if (codec instanceof ListCodec) {
      element = (codec as ListCodec<T, unknown>).element;
      list = listView(element, readerOf(bytes), 0, bytes?.length ?? 0);
    } else {
      throw invalidValue('the codec of a list or an array');
    }
    checkIndex(index, list.length);
    const items: Item<T>[] = itemsOf(element, list);
    items[index] = value as T;
    return written(element, items, codec instanceof ArrayCodec, bytes?.length ?? 0);
  };
}

/** Gets the elements of a set of the `codec` from its `bytes`, which are absent when empty. */
function setElements<T>(codec: Codec<Set<T>, unknown>, bytes: Uint8Array | undefined): [Codec<T>, EncodedList<T>] {
  if (!(codec instanceof SetCodec)) {
    throw invalidValue('the codec of a set');
  }
  const element: Codec<T> = (codec as SetCodec<T, unknown>).element;
  return [element, listView(element, readerOf(bytes), 0, bytes?.length ?? 0) as EncodedList<T>];
}

/**
 * Gets the edit of a set of the `codec`, which adds the `value` in its order.
 *
 * - A `value` that is in the set leaves it as it is.
 * - An absent set gets its first element.
 */
export function setWithElement<T>(codec: Codec<Set<T>, unknown>, value: Built<T>): Edit {
  return (bytes: Uint8Array | undefined): Uint8Array | undefined => {
    const [element, list]: [Codec<T>, EncodedList<T>] = setElements(codec, bytes);
    const [item, native]: [Item<T>, T] = encodeKey(element, value);
    const index: number = search(list, element, native);
    if (index >= 0) {
      return undefined;
    }
    const items: Item<T>[] = itemsOf(element, list);
    items.splice(-1 - index, 0, item);
    return written(element, items, false, bytes?.length ?? 0);
  };
}

/**
 * Gets the edit of a set of the `codec`, which removes the `value`.
 *
 * - A `value` that isn't in the set leaves it as it is, and so does one that isn't a value of the type.
 */
export function setWithoutElement<T>(codec: Codec<Set<T>, unknown>, value: Built<T>): Edit {
  return (bytes: Uint8Array | undefined): Uint8Array | undefined => {
    const [element, list]: [Codec<T>, EncodedList<T>] = setElements(codec, bytes);
    const key: [Item<T>, T] | undefined = tryEncodeKey(element, value);
    const index: number = key === undefined ? -1 : search(list, element, key[1]);
    if (index < 0) {
      return undefined;
    }
    const items: Item<T>[] = itemsOf(element, list);
    items.splice(index, 1);
    return written(element, items, false, bytes!.length);
  };
}

/** The codecs, the keys and the values of a map. */
type Entries<K, V> = [[Codec<K>, Codec<V>], EncodedList<K>, EncodedList<V>];

/** Gets the entries of a map of the `codec` from its `bytes`, which are absent when empty. */
function mapEntries<K, V>(codec: Codec<Map<K, V>, unknown>, bytes: Uint8Array | undefined): Entries<K, V> {
  if (!(codec instanceof MapCodec)) {
    throw invalidValue('the codec of a map');
  }
  const codecs: [Codec<K>, Codec<V>] = (codec as MapCodec<K, unknown, V, unknown>).elements;
  const r: Reader = readerOf(bytes);
  const end: number = bytes?.length ?? 0;
  const keysEnd: number = end === 0 ? 0 : r.u32(0);
  const keys: EncodedList<K> = listView(codecs[0], r, Math.min(4, end), keysEnd) as EncodedList<K>;
  const values: EncodedList<V> = arrayView(codecs[1], keys.length, r, keysEnd, end) as EncodedList<V>;
  return [codecs, keys, values];
}

/**
 * Gets the edit of a map of the `codec`, which sets the value of the `key` to the `value`.
 *
 * - A `key` that isn't in the map is added in the order of the keys.
 * - An absent map gets its first entry.
 */
export function mapWithEntry<K, V>(codec: Codec<Map<K, V>, unknown>, key: K, value: Built<V>): Edit {
  return (bytes: Uint8Array | undefined): Uint8Array => {
    const [codecs, keyList, valueList]: Entries<K, V> = mapEntries(codec, bytes);
    const [item, native]: [Item<K>, K] = encodeKey(codecs[0], key);
    const index: number = search(keyList, codecs[0], native);
    const keys: Item<K>[] = itemsOf(codecs[0], keyList);
    const values: Item<V>[] = itemsOf(codecs[1], valueList);
    if (index >= 0) {
      values[index] = value as V;
    } else {
      keys.splice(-1 - index, 0, item);
      values.splice(-1 - index, 0, value as V);
    }
    return writtenMap(codecs, keys, values, bytes?.length ?? 0);
  };
}

/**
 * Gets the edit of a map of the `codec`, which removes the entry of the `key`.
 *
 * - A `key` that isn't in the map leaves it as it is, and so does one that isn't a value of the type.
 */
export function mapWithoutEntry<K, V>(codec: Codec<Map<K, V>, unknown>, key: K): Edit {
  return (bytes: Uint8Array | undefined): Uint8Array | undefined => {
    const [codecs, keyList, valueList]: Entries<K, V> = mapEntries(codec, bytes);
    const found: [Item<K>, K] | undefined = tryEncodeKey(codecs[0], key);
    const index: number = found === undefined ? -1 : search(keyList, codecs[0], found[1]);
    if (index < 0) {
      return undefined;
    }
    const keys: Item<K>[] = itemsOf(codecs[0], keyList);
    const values: Item<V>[] = itemsOf(codecs[1], valueList);
    keys.splice(index, 1);
    values.splice(index, 1);
    return writtenMap(codecs, keys, values, bytes!.length);
  };
}
