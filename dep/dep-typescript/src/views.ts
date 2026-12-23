/**
 * The views of lists, arrays, sets and maps: read-only interfaces of any form, and lazy views of bytes.
 *
 * - A native array, `Set` or `Map` is a view, and so is a view of encoded elements.
 * - A view of encoded elements reads an element when it is got, and never the others.
 * - Its bytes are checked when the ref that holds it is made, so its reads don't fail.
 *
 * @module
 */

import type { Codec } from './codec.ts';
import { MAX_LEVELS, type Reader } from './reader.ts';

/** A read-only list or array of any form: a native array, or a view of encoded elements. */
export interface ListView<T> extends Iterable<T> {
  /** The number of elements. */
  readonly length: number;

  /** Gets the element at the `index`, which counts back from the end when negative. */
  at(index: number): T | undefined;
}

/**
 * A read-only set of any form: a native `Set`, or a view of encoded elements.
 *
 * - The set is searched by a value `T`, and has the views `V` of its elements. (ex: a struct and its ref)
 * - A view of encoded elements finds a value by a binary search, since they are in order.
 */
export interface SetView<T, V = T> extends Iterable<V> {
  /** The number of elements. */
  readonly size: number;

  /** Checks if the set has the `value`. */
  has(value: T): boolean;
}

/**
 * A read-only map of any form: a native `Map`, or a view of encoded entries.
 *
 * - The map is searched by a key `K`, and has the views `KV` of its keys and `V` of its values.
 * - A view of encoded entries finds a key by a binary search, since they are in order.
 */
export interface MapView<K, V, KV = K> extends Iterable<[KV, V]> {
  /** The number of entries. */
  readonly size: number;

  /** Gets the value of the `key`, or `undefined` when the map doesn't have it. */
  get(key: K): V | undefined;

  /** Checks if the map has the `key`. */
  has(key: K): boolean;

  /** Gets the keys, in order. */
  keys(): Iterable<KV>;

  /** Gets the values, in the order of their keys. */
  values(): Iterable<V>;

  /** Gets the entries, in the order of their keys. */
  entries(): Iterable<[KV, V]>;
}

/**
 * A view of encoded elements: bits, values back to back, or values after their end list.
 *
 * - The elements are bits when there is no codec.
 * - Values back to back have their size, which is 0 for values without bytes.
 * - Values after their end list have a size of -1, and the `start` is the offset of the end list.
 */
export class EncodedList<V> implements ListView<V> {
  readonly length: number;

  /** The reader. */
  private readonly r: Reader;

  /** The codec of the elements, or `undefined` when they are bits. */
  private readonly codec: Codec<unknown, V> | undefined;

  /** The offset of the first element, or of the end list. */
  private readonly start: number;

  /** The offset of the end of the last element. */
  private readonly end: number;

  /** The size of an element, or -1 when the elements are after their end list. */
  private readonly size: number;

  /** Creates a new view of the `length` of elements from the `start` to the `end`. */
  constructor(
    r: Reader,
    codec: Codec<unknown, V> | undefined,
    start: number,
    end: number,
    size: number,
    length: number,
  ) {
    this.r = r;
    this.codec = codec;
    this.start = start;
    this.end = end;
    this.size = size;
    this.length = length;
  }

  at(index: number): V | undefined {
    const at: number = index < 0 ? index + this.length : index;
    if (!(at >= 0 && at < this.length)) {
      return undefined;
    }
    if (this.codec === undefined) {
      return this.r.bit(this.start + (at >>> 3), at & 7) as V;
    }
    return this.codec.view(this.r, this.startOf(at), this.endOf(at));
  }

  *[Symbol.iterator](): Iterator<V> {
    for (let index: number = 0; index < this.length; index++) {
      yield this.at(index)!;
    }
  }

  /** Decodes the element at the `index`, which is in the list. */
  decode(index: number): unknown {
    if (this.codec === undefined) {
      return this.r.bit(this.start + (index >>> 3), index & 7);
    }
    return this.codec.read(this.r, this.startOf(index), this.endOf(index), MAX_LEVELS);
  }

  /** Gets the encoding of the element at the `index`, which is in the list and isn't a bit, as a view of its bytes. */
  encoded(index: number): Uint8Array {
    return this.r.bytes.subarray(this.startOf(index), this.endOf(index));
  }

  /** Gets the offset of the element at the `index`, which is in the list. */
  private startOf(index: number): number {
    if (this.size >= 0) {
      return this.start + index * this.size;
    }
    return index === 0 ? this.start + 4 * (this.length - 1) : this.r.end(this.start, index - 1);
  }

  /** Gets the offset of the end of the element at the `index`, which is in the list. */
  private endOf(index: number): number {
    if (this.size >= 0) {
      return this.start + (index + 1) * this.size;
    }
    return index + 1 === this.length ? this.end : this.r.end(this.start, index);
  }
}

/**
 * Gets the index of the `value` in the `list`, which is in order.
 *
 * - A `value` that isn't there gets `-1 - index`, where the `index` is where it would go.
 */
export function search<T>(list: EncodedList<unknown>, codec: Codec<T>, value: T): number {
  let low: number = 0;
  let high: number = list.length;
  while (low < high) {
    const mid: number = (low + high) >>> 1;
    const order: number = codec.compare(list.decode(mid) as T, value);
    if (order === 0) {
      return mid;
    }
    if (order < 0) {
      low = mid + 1;
    } else {
      high = mid;
    }
  }
  return -1 - low;
}

/** A view of an encoded set. */
export class EncodedSet<T, V> implements SetView<T, V> {
  /** The elements. */
  private readonly list: EncodedList<V>;

  /** The codec of the elements. */
  private readonly codec: Codec<T, V>;

  /** Creates a new view of the set of the `list` of elements of the `codec`. */
  constructor(list: EncodedList<V>, codec: Codec<T, V>) {
    this.list = list;
    this.codec = codec;
  }

  get size(): number {
    return this.list.length;
  }

  has(value: T): boolean {
    return search(this.list, this.codec, value) >= 0;
  }

  [Symbol.iterator](): Iterator<V> {
    return this.list[Symbol.iterator]();
  }
}

/** A view of an encoded map. */
export class EncodedMap<K, KV, VV> implements MapView<K, VV, KV> {
  /** The keys. */
  private readonly keyList: EncodedList<KV>;

  /** The values, one for each key. */
  private readonly valueList: EncodedList<VV>;

  /** The codec of the keys. */
  private readonly codec: Codec<K, KV>;

  /** Creates a new view of the map of the `keys` of the `codec` and their `values`. */
  constructor(keys: EncodedList<KV>, values: EncodedList<VV>, codec: Codec<K, KV>) {
    this.keyList = keys;
    this.valueList = values;
    this.codec = codec;
  }

  get size(): number {
    return this.keyList.length;
  }

  get(key: K): VV | undefined {
    const index: number = search(this.keyList, this.codec, key);
    return index < 0 ? undefined : this.valueList.at(index);
  }

  has(key: K): boolean {
    return search(this.keyList, this.codec, key) >= 0;
  }

  keys(): Iterable<KV> {
    return this.keyList;
  }

  values(): Iterable<VV> {
    return this.valueList;
  }

  *entries(): Generator<[KV, VV]> {
    for (let index: number = 0; index < this.keyList.length; index++) {
      yield [this.keyList.at(index)!, this.valueList.at(index)!];
    }
  }

  [Symbol.iterator](): Iterator<[KV, VV]> {
    return this.entries();
  }
}
