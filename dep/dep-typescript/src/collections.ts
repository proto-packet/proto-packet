/**
 * The codecs of lists, arrays, sets, maps and optional values, of the codecs of their elements.
 *
 * - The codec of an element is resolved on first use, so it can be a type that isn't defined yet.
 * - A set is a `Set` and a map is a `Map`, written in the order of their type.
 * - A set and a map are checked to have no equal elements.
 * - A list, a set or a map can be mapped from other elements when it is written. (see `build.ts`)
 *
 * @module
 */

import { checkList, MappedMap, MappedSet, type MappedList } from './build.ts';
import { type Codec, type Elem, resolve } from './codec.ts';
import { invalid, invalidJson, invalidValue, tooShort } from './error.ts';
import { type Json, JsonObject, jsonType, stringJson } from './json.ts';
import type { Reader } from './reader.ts';
import { bitset, bitsetLength, boolsJson, readBits, readBools, writeBits } from './scalars.ts';
import { EncodedList, EncodedMap, EncodedSet, type ListView, type MapView, type SetView } from './views.ts';
import type { Writer } from './writer.ts';

/** Checks the `value` is an array, of the `len` when there is one, and gets it. */
function checkArray<T>(value: T[], len?: number): T[] {
  if (!Array.isArray(value)) {
    throw invalidValue('an array');
  }
  if (len !== undefined && value.length !== len) {
    throw invalidValue(`an array of ${len} elements`);
  }
  return value;
}

/** Compares the lists `a` and `b` by their elements with the `codec`, where a prefix is first. */
function compareLists<T>(codec: Codec<T>, a: T[], b: T[]): number {
  const len: number = Math.min(a.length, b.length);
  for (let index: number = 0; index < len; index++) {
    const order: number = codec.compare(a[index]!, b[index]!);
    if (order !== 0) {
      return order;
    }
  }
  return a.length < b.length ? -1 : a.length > b.length ? 1 : 0;
}

/** Gets the JSON text of the `values` with the `codec`. */
function listJson<T>(codec: Codec<T>, values: T[]): string {
  let json: string = '';
  for (let index: number = 0; index < values.length; index++) {
    json += (index === 0 ? '' : ',') + codec.toJson(values[index]!);
  }
  return '[' + json + ']';
}

/** Reads a list of values from the `json` with the `codec`. */
function readList<T>(codec: Codec<T>, json: Json, levels: number): T[] {
  if (!Array.isArray(json)) {
    throw invalidJson(`expected an array, got ${jsonType(json)}`);
  }
  const values: T[] = new Array<T>(json.length);
  for (let index: number = 0; index < json.length; index++) {
    values[index] = codec.readJson(json[index]!, levels);
  }
  return values;
}

/**
 * Writes the `count` of `values` with the `codec` after their end list, and the count when it `isCounted`.
 *
 * - Each end is from the start of the end list, which is after the count.
 */
function writeEnded<T>(
  w: Writer,
  codec: Writes<T>,
  count: number,
  values: Iterable<T>,
  levels: number,
  isCounted: boolean,
): void {
  if (count === 0) {
    return;
  }
  const start: number = w.length;
  if (isCounted) {
    const offset: number = w.reserve(4);
    w.view.setUint32(offset, count, true);
  }
  const ends: number = w.reserve(4 * (count - 1));
  let index: number = 0;
  for (const value of values) {
    codec.write(w, value, levels);
    if (index + 1 < count) {
      w.setEnd(ends + 4 * index, ends);
    }
    index++;
  }
  w.checkLen(start);
}

/**
 * Reads the `count` of values with the `codec`, from their end list at `start` to the `end`.
 *
 * - The values are pushed as they are read, so a count that the bytes are too short for allocates nothing.
 */
function readEnded<T>(r: Reader, codec: Codec<T>, start: number, end: number, count: number, levels: number): T[] {
  const values: T[] = [];
  checkEnded(r, codec, start, end, count, levels, (_: number, from: number, to: number): void => {
    values.push(codec.read(r, from, to, levels));
  });
  return values;
}

/**
 * Checks the end list of the `count` of values of the `codec` at `start`, and checks each value to the `end`.
 *
 * - Each value is read with the `read` function, which `check` is when there is none.
 */
function checkEnded<T>(
  r: Reader,
  codec: Codec<T>,
  start: number,
  end: number,
  count: number,
  levels: number,
  read?: (index: number, from: number, to: number) => void,
): void {
  if (count === 0) {
    r.exact(start, end, 0);
    return;
  }
  const size: number = 4 * (count - 1);
  if (end - start < size) {
    throw tooShort(size, end - start);
  }
  r.ends(start, end, count - 1);
  let from: number = start + size;
  for (let index: number = 0; index < count; index++) {
    const to: number = index + 1 < count ? r.end(start, index) : end;
    if (codec.size >= 0) {
      r.exact(from, to, codec.size);
    }
    if (read === undefined) {
      codec.check(r, from, to, levels);
    } else {
      read(index, from, to);
    }
    from = to;
  }
}

/** How the values of a list or an array are written: their size, their kind and the write of each. */
export type Writes<T> = Pick<Codec<T>, 'size' | 'kind' | 'write'>;

/** The way the values of a list or an array are stored. */
type Storage = 'bits' | 'packed' | 'none' | 'ended';

/** Gets the way the values of the `codec` are stored in a list or an array. */
function storage(codec: Writes<never>): Storage {
  if (codec.kind === 'bool') {
    return 'bits';
  }
  if (codec.size > 0) {
    return 'packed';
  }
  return codec.size === 0 ? 'none' : 'ended';
}

/** Writes the `count` of `values` of the `codec` as a list. */
export function writeList<T>(w: Writer, codec: Writes<T>, count: number, values: Iterable<T>, levels: number): void {
  if (count === 0) {
    return;
  }
  switch (storage(codec)) {
    case 'bits':
      writeBits(w, count, values as Iterable<boolean>, true);
      return;
    case 'packed':
      for (const element of values) {
        codec.write(w, element, levels);
      }
      return;
    default:
      writeEnded(w, codec, count, values, levels, true);
  }
}

/** Writes the `count` of `values` of the `codec` as an array. */
export function writeArray<T>(w: Writer, codec: Writes<T>, count: number, values: Iterable<T>, levels: number): void {
  switch (storage(codec)) {
    case 'bits':
      writeBits(w, count, values as Iterable<boolean>, false);
      return;
    case 'ended':
      writeEnded(w, codec, count, values, levels, false);
      return;
    default:
      for (const element of values) {
        codec.write(w, element, levels);
      }
  }
}

/** Checks the count of the list of variable-size values, or of values of no size, at the `start`. */
function listCount(r: Reader, start: number, end: number): number {
  if (end - start < 4) {
    throw tooShort(4, end - start);
  }
  const count: number = r.u32(start);
  if (count === 0) {
    throw invalid('InvalidList');
  }
  return count;
}

/** Checks the size of the list of fixed-size values from the `start` to the `end`, and gets its count. */
function packedCount(start: number, end: number, size: number): number {
  if ((end - start) % size !== 0) {
    throw invalid('InvalidList');
  }
  return (end - start) / size;
}

/** Gets the view of the list of the `codec` from the `start` to the `end`, whose bytes are checked. */
export function listView<V>(codec: Codec<unknown, V>, r: Reader, start: number, end: number): EncodedList<V> {
  if (codec.kind === 'bool') {
    return new EncodedList<V>(r, undefined, start, end, 0, bitsetLength(r, start, end));
  }
  if (start === end) {
    return new EncodedList<V>(r, codec, start, end, 0, 0);
  }
  if (codec.size > 0) {
    return new EncodedList<V>(r, codec, start, end, codec.size, (end - start) / codec.size);
  }
  return new EncodedList<V>(r, codec, start + 4, end, -1, r.u32(start));
}

/** Gets the view of the array of the `len` of the `codec` from the `start` to the `end`, whose bytes are checked. */
export function arrayView<V>(
  codec: Codec<unknown, V>,
  len: number,
  r: Reader,
  start: number,
  end: number,
): EncodedList<V> {
  switch (storage(codec)) {
    case 'bits':
      return new EncodedList<V>(r, undefined, start, end, 0, len);
    case 'ended':
      return new EncodedList<V>(r, codec, start, end, -1, len);
    default:
      return new EncodedList<V>(r, codec, start, end, codec.size, len);
  }
}

/**
 * The codec of a list.
 *
 * - The values of a fixed-size type are back to back, and the count is the length over the size.
 * - The values of a `bool` are a bitset.
 * - The values of a variable-size type, or of a type of no size, have their count and end list.
 */
export class ListCodec<T, V> implements Codec<T[], ListView<V>> {
  readonly size: number = -1;

  /** The element, or the function that gets it. */
  private readonly elem: Elem<T, V>;

  /** The codec of the elements, once it is resolved. */
  private codec: Codec<T, V> | undefined;

  /** Creates a new codec of a list of the `elem`. */
  constructor(elem: Elem<T, V>) {
    this.elem = elem;
  }

  /** Gets the codec of the elements. */
  get element(): Codec<T, V> {
    return (this.codec ??= resolve(this.elem));
  }

  write(w: Writer, value: T[], levels: number): void {
    const values: T[] | MappedList<T> = checkList(value, 'an array');
    writeList(w, this.element, values.length, values, levels);
  }

  read(r: Reader, start: number, end: number, levels: number): T[] {
    const codec: Codec<T> = this.element;
    if (codec.kind === 'bool') {
      return bitset.read(r, start, end, levels) as T[];
    }
    if (start === end) {
      return [];
    }
    if (codec.size > 0) {
      const size: number = codec.size;
      const values: T[] = new Array<T>(packedCount(start, end, size));
      for (let index: number = 0; index < values.length; index++) {
        values[index] = codec.read(r, start + index * size, start + index * size + size, levels);
      }
      return values;
    }
    return readEnded(r, codec, start + 4, end, listCount(r, start, end), levels);
  }

  check(r: Reader, start: number, end: number, levels: number): void {
    const codec: Codec<T> = this.element;
    if (codec.kind === 'bool') {
      bitsetLength(r, start, end);
    } else if (start === end) {
      return;
    } else if (codec.size > 0) {
      const size: number = codec.size;
      const count: number = packedCount(start, end, size);
      for (let index: number = 0; index < count; index++) {
        codec.check(r, start + index * size, start + index * size + size, levels);
      }
    } else {
      checkEnded(r, codec, start + 4, end, listCount(r, start, end), levels);
    }
  }

  view(r: Reader, start: number, end: number): ListView<V> {
    return listView(this.element, r, start, end);
  }

  compare(a: T[], b: T[]): number {
    return compareLists(this.element, a, b);
  }

  toJson(value: T[]): string {
    const codec: Codec<T> = this.element;
    return codec.kind === 'bool' ? boolsJson(value as boolean[]) : listJson(codec, checkArray(value));
  }

  readJson(json: Json, levels: number): T[] {
    return readList(this.element, json, levels);
  }
}

/** Creates the codec of a list of the `elem`. */
export function list<T, V>(elem: Elem<T, V>): Codec<T[], ListView<V>> {
  return new ListCodec(elem);
}

/**
 * The codec of an array.
 *
 * - The values of a fixed-size type are back to back.
 * - The values of a `bool` are bits, 8 to a byte.
 * - The values of a variable-size type have their end list.
 * - The values of a type with no size are no bytes.
 */
export class ArrayCodec<T, V> implements Codec<T[], ListView<V>> {
  /** The length. */
  readonly len: number;

  /** The element, or the function that gets it. */
  private readonly elem: Elem<T, V>;

  /** The codec of the elements, once it is resolved. */
  private codec: Codec<T, V> | undefined;

  /** Creates a new codec of an array of the `len` of the `elem`. */
  constructor(elem: Elem<T, V>, len: number) {
    this.elem = elem;
    this.len = len;
  }

  /** Gets the codec of the elements. */
  get element(): Codec<T, V> {
    return (this.codec ??= resolve(this.elem));
  }

  get size(): number {
    const codec: Codec<T> = this.element;
    switch (storage(codec)) {
      case 'bits':
        return Math.ceil(this.len / 8);
      case 'ended':
        return -1;
      default:
        return this.len * codec.size;
    }
  }

  write(w: Writer, value: T[], levels: number): void {
    const values: T[] | MappedList<T> = checkList(value, 'an array');
    if (values.length !== this.len) {
      throw invalidValue(`an array of ${this.len} elements`);
    }
    writeArray(w, this.element, this.len, values, levels);
  }

  read(r: Reader, start: number, end: number, levels: number): T[] {
    const codec: Codec<T> = this.element;
    const len: number = this.len;
    switch (storage(codec)) {
      case 'bits':
        this.checkBits(r, start, end);
        return readBits(r, start, len) as T[];
      case 'ended':
        return readEnded(r, codec, start, end, len, levels);
      default: {
        const size: number = codec.size;
        const values: T[] = new Array<T>(len);
        for (let index: number = 0; index < len; index++) {
          values[index] = codec.read(r, start + index * size, start + index * size + size, levels);
        }
        return values;
      }
    }
  }

  check(r: Reader, start: number, end: number, levels: number): void {
    const codec: Codec<T> = this.element;
    const len: number = this.len;
    switch (storage(codec)) {
      case 'bits':
        this.checkBits(r, start, end);
        return;
      case 'ended':
        checkEnded(r, codec, start, end, len, levels);
        return;
      default: {
        const size: number = codec.size;
        for (let index: number = 0; index < len; index++) {
          codec.check(r, start + index * size, start + index * size + size, levels);
        }
      }
    }
  }

  /** Checks the bytes of the bits from the `start` to the `end`, and the unused bits of the last one. */
  private checkBits(r: Reader, start: number, end: number): void {
    r.exact(start, end, Math.ceil(this.len / 8));
    if (this.len % 8 !== 0) {
      r.unused(end - 1, this.len % 8);
    }
  }

  view(r: Reader, start: number, end: number): ListView<V> {
    return arrayView(this.element, this.len, r, start, end);
  }

  compare(a: T[], b: T[]): number {
    return compareLists(this.element, a, b);
  }

  toJson(value: T[]): string {
    return listJson(this.element, checkArray(value, this.len));
  }

  readJson(json: Json, levels: number): T[] {
    if (!Array.isArray(json)) {
      throw invalidJson(`expected an array, got ${jsonType(json)}`);
    }
    if (json.length !== this.len) {
      throw invalidJson(`expected an array of ${this.len} elements, got ${json.length}`);
    }
    return readList(this.element, json, levels);
  }
}

/** Creates the codec of an array of the `len` of the `elem`. */
export function array<T, V>(elem: Elem<T, V>, len: number): Codec<T[], ListView<V>> {
  return new ArrayCodec(elem, len);
}

/** Gets the values of the `set` in their order, checking that no two are equal with the `codec`. */
function sortedSet<T>(codec: Codec<T>, set: Set<T>): T[] {
  if (!(set instanceof Set)) {
    throw invalidValue('a Set');
  }
  const values: T[] = [...set];
  if (!isStrictlyIncreasing(codec, values)) {
    values.sort((a: T, b: T): number => codec.compare(a, b));
    if (!isStrictlyIncreasing(codec, values)) {
      throw invalid('InvalidSet');
    }
  }
  return values;
}

/** Checks if the `values` are strictly increasing in the order of the `codec`. */
function isStrictlyIncreasing<T>(codec: Codec<T>, values: T[]): boolean {
  for (let index: number = 1; index < values.length; index++) {
    if (codec.compare(values[index - 1]!, values[index]!) >= 0) {
      return false;
    }
  }
  return true;
}

/**
 * Gets the `values`, checking each is after the one before it in the order of the `codec`.
 *
 * - The `reason` is the reason of the error when one isn't.
 */
function* inOrder<T>(codec: Codec<T>, values: Iterable<T>, reason: 'InvalidSet' | 'InvalidMap'): Generator<T> {
  let isFirst: boolean = true;
  let last: T | undefined = undefined;
  for (const value of values) {
    if (!isFirst && codec.compare(last as T, value) >= 0) {
      throw invalid(reason);
    }
    isFirst = false;
    last = value;
    yield value;
  }
}

/**
 * The codec of a set, which is stored as the list of its values in their order.
 *
 * - The values are written in their order, and two that are equal in it can't be written.
 */
export class SetCodec<T, V> implements Codec<Set<T>, SetView<T, V>> {
  readonly size: number = -1;

  /** The list of the values. */
  private readonly list: ListCodec<T, V>;

  /** The element, or the function that gets it. */
  private readonly elem: Elem<T, V>;

  /** The codec of the elements, once it is resolved. */
  private codec: Codec<T, V> | undefined;

  /** Creates a new codec of a set of the `elem`. */
  constructor(elem: Elem<T, V>) {
    this.elem = elem;
    this.list = new ListCodec(elem);
  }

  /** Gets the codec of the elements. */
  get element(): Codec<T, V> {
    return (this.codec ??= resolve(this.elem));
  }

  write(w: Writer, value: Set<T>, levels: number): void {
    const codec: Codec<T> = this.element;
    const set: Set<T> | MappedSet<T> = value;
    if (set instanceof MappedSet) {
      writeList(w, codec, set.size, inOrder(codec, set, 'InvalidSet'), levels);
    } else {
      const values: T[] = sortedSet(codec, set);
      writeList(w, codec, values.length, values, levels);
    }
  }

  read(r: Reader, start: number, end: number, levels: number): Set<T> {
    const values: T[] = this.list.read(r, start, end, levels);
    if (!isStrictlyIncreasing(this.element, values)) {
      throw invalid('InvalidSet');
    }
    return new Set(values);
  }

  check(r: Reader, start: number, end: number, levels: number): void {
    this.read(r, start, end, levels);
  }

  view(r: Reader, start: number, end: number): SetView<T, V> {
    const codec: Codec<T, V> = this.element;
    return new EncodedSet(listView(codec, r, start, end), codec);
  }

  compare(a: Set<T>, b: Set<T>): number {
    const codec: Codec<T> = this.element;
    return compareLists(codec, sortedSet(codec, a), sortedSet(codec, b));
  }

  toJson(value: Set<T>): string {
    const codec: Codec<T> = this.element;
    const values: T[] = sortedSet(codec, value);
    return codec.kind === 'bool' ? boolsJson(values as boolean[]) : listJson(codec, values);
  }

  readJson(json: Json, levels: number): Set<T> {
    const codec: Codec<T> = this.element;
    const values: T[] = codec.kind === 'bool' ? (readBools(json) as T[]) : readList(codec, json, levels);
    const sorted: T[] = [...values].sort((a: T, b: T): number => codec.compare(a, b));
    if (!isStrictlyIncreasing(codec, sorted)) {
      throw invalidJson('a repeated element');
    }
    return new Set(sorted);
  }
}

/** Creates the codec of a set of the `elem`. */
export function set<T, V>(elem: Elem<T, V>): Codec<Set<T>, SetView<T, V>> {
  return new SetCodec(elem);
}

/**
 * Gets the entries of the `map` in the order of their keys.
 *
 * - The keys are checked to be unequal with the `codec`.
 */
function sortedEntries<K, V>(codec: Codec<K>, map: Map<K, V>): [K, V][] {
  if (!(map instanceof Map)) {
    throw invalidValue('a Map');
  }
  const entries: [K, V][] = [...map];
  const isSorted = (): boolean => {
    for (let index: number = 1; index < entries.length; index++) {
      if (codec.compare(entries[index - 1]![0], entries[index]![0]) >= 0) {
        return false;
      }
    }
    return true;
  };
  if (!isSorted()) {
    entries.sort((a: [K, V], b: [K, V]): number => codec.compare(a[0], b[0]));
    if (!isSorted()) {
      throw invalid('InvalidMap');
    }
  }
  return entries;
}

/** Gets the keys of the `entries`. */
function* keysOf<K, V>(entries: Iterable<[K, V]>): Generator<K> {
  for (const entry of entries) {
    yield entry[0];
  }
}

/** Gets the values of the `entries`. */
function* valuesOf<K, V>(entries: Iterable<[K, V]>): Generator<V> {
  for (const entry of entries) {
    yield entry[1];
  }
}

/**
 * The codec of a map, stored as the end of its keys, the list of its keys and the array of values.
 *
 * - The keys are written in their order, and two that are equal in it can't be written.
 * - The JSON is an object when the keys are text, and else a list of `[key, value]` entries.
 */
export class MapCodec<K, KV, V, VV> implements Codec<Map<K, V>, MapView<K, VV, KV>> {
  readonly size: number = -1;

  /** The key, or the function that gets it. */
  private readonly keyElem: Elem<K, KV>;

  /** The value, or the function that gets it. */
  private readonly valueElem: Elem<V, VV>;

  /** The codecs of the keys and the values, once they are resolved. */
  private codecs: [Codec<K, KV>, Codec<V, VV>] | undefined;

  /** The list of the keys. */
  private readonly keys: ListCodec<K, KV>;

  /** Creates a new codec of a map of the `key` to the `value`. */
  constructor(key: Elem<K, KV>, value: Elem<V, VV>) {
    this.keyElem = key;
    this.valueElem = value;
    this.keys = new ListCodec(key);
  }

  /** Gets the codecs of the keys and the values. */
  get elements(): [Codec<K, KV>, Codec<V, VV>] {
    return (this.codecs ??= [resolve(this.keyElem), resolve(this.valueElem)]);
  }

  write(w: Writer, value: Map<K, V>, levels: number): void {
    const [keyCodec, valueCodec]: [Codec<K>, Codec<V>] = this.elements;
    const map: Map<K, V> | MappedMap<K, V> = value;
    let count: number;
    let entries: Iterable<[K, V]>;
    let keys: Iterable<K>;
    if (map instanceof MappedMap) {
      count = map.size;
      entries = map;
      keys = inOrder(keyCodec, keysOf(map), 'InvalidMap');
    } else {
      const sorted: [K, V][] = sortedEntries(keyCodec, map);
      count = sorted.length;
      entries = sorted;
      keys = keysOf(sorted);
    }
    if (count === 0) {
      return;
    }
    const start: number = w.reserve(4);
    writeList(w, keyCodec, count, keys, levels);
    w.setEnd(start, start);
    writeArray(w, valueCodec, count, valuesOf(entries), levels);
  }

  read(r: Reader, start: number, end: number, levels: number): Map<K, V> {
    const [keyCodec, valueCodec]: [Codec<K>, Codec<V>] = this.elements;
    if (start === end) {
      return new Map();
    }
    const keysEnd: number = this.keysEnd(r, start, end);
    const keys: K[] = this.keys.read(r, start + 4, start + keysEnd, levels);
    const values: ArrayCodec<V, unknown> = new ArrayCodec(valueCodec, keys.length);
    if (values.size >= 0) {
      r.exact(start + keysEnd, end, values.size);
    }
    const read: V[] = values.read(r, start + keysEnd, end, levels);
    if (!isStrictlyIncreasing(keyCodec, keys)) {
      throw invalid('InvalidMap');
    }
    const map: Map<K, V> = new Map();
    for (let index: number = 0; index < keys.length; index++) {
      map.set(keys[index]!, read[index]!);
    }
    return map;
  }

  check(r: Reader, start: number, end: number, levels: number): void {
    const [keyCodec, valueCodec]: [Codec<K>, Codec<V>] = this.elements;
    if (start === end) {
      return;
    }
    const keysEnd: number = this.keysEnd(r, start, end);
    const keys: K[] = this.keys.read(r, start + 4, start + keysEnd, levels);
    const values: ArrayCodec<V, unknown> = new ArrayCodec(valueCodec, keys.length);
    if (values.size >= 0) {
      r.exact(start + keysEnd, end, values.size);
    }
    values.check(r, start + keysEnd, end, levels);
    if (!isStrictlyIncreasing(keyCodec, keys)) {
      throw invalid('InvalidMap');
    }
  }

  /** Checks the end of the keys of the map from the `start` to the `end`, which has entries, and gets it. */
  private keysEnd(r: Reader, start: number, end: number): number {
    if (end - start < 4) {
      throw tooShort(4, end - start);
    }
    const keysEnd: number = r.u32(start);
    if (keysEnd <= 4 || keysEnd > end - start) {
      throw invalid('InvalidMap');
    }
    return keysEnd;
  }

  view(r: Reader, start: number, end: number): MapView<K, VV, KV> {
    const [keyCodec, valueCodec]: [Codec<K, KV>, Codec<V, VV>] = this.elements;
    if (start === end) {
      return new EncodedMap(listView(keyCodec, r, start, end), arrayView(valueCodec, 0, r, end, end), keyCodec);
    }
    const keysEnd: number = start + r.u32(start);
    const keys: EncodedList<KV> = listView(keyCodec, r, start + 4, keysEnd);
    return new EncodedMap(keys, arrayView(valueCodec, keys.length, r, keysEnd, end), keyCodec);
  }

  compare(a: Map<K, V>, b: Map<K, V>): number {
    const [keyCodec, valueCodec]: [Codec<K>, Codec<V>] = this.elements;
    const x: [K, V][] = sortedEntries(keyCodec, a);
    const y: [K, V][] = sortedEntries(keyCodec, b);
    const len: number = Math.min(x.length, y.length);
    for (let index: number = 0; index < len; index++) {
      const order: number =
        keyCodec.compare(x[index]![0], y[index]![0]) || valueCodec.compare(x[index]![1], y[index]![1]);
      if (order !== 0) {
        return order;
      }
    }
    return x.length < y.length ? -1 : x.length > y.length ? 1 : 0;
  }

  toJson(value: Map<K, V>): string {
    const [keyCodec, valueCodec]: [Codec<K>, Codec<V>] = this.elements;
    const entries: [K, V][] = sortedEntries(keyCodec, value);
    const key = keyCodec.key;
    let json: string = '';
    for (let index: number = 0; index < entries.length; index++) {
      const [k, v]: [K, V] = entries[index]!;
      json += index === 0 ? '' : ',';
      if (key === undefined) {
        json += '[' + keyCodec.toJson(k) + ',' + valueCodec.toJson(v) + ']';
      } else {
        json += stringJson(key.text(k)) + ':' + valueCodec.toJson(v);
      }
    }
    return key === undefined ? '[' + json + ']' : '{' + json + '}';
  }

  readJson(json: Json, levels: number): Map<K, V> {
    const [keyCodec, valueCodec]: [Codec<K>, Codec<V>] = this.elements;
    const key = keyCodec.key;
    const entries: [K, V][] = [];
    if (key !== undefined) {
      if (!(json instanceof JsonObject)) {
        throw invalidJson(`expected an object, got ${jsonType(json)}`);
      }
      for (let index: number = 0; index < json.keys.length; index++) {
        entries.push([key.parse(json.keys[index]!), valueCodec.readJson(json.values[index]!, levels)]);
      }
    } else {
      if (!Array.isArray(json)) {
        throw invalidJson(`expected an array of entries, got ${jsonType(json)}`);
      }
      for (const entry of json) {
        if (!Array.isArray(entry) || entry.length !== 2) {
          throw invalidJson('expected an entry of a key & a value');
        }
        entries.push([keyCodec.readJson(entry[0]!, levels), valueCodec.readJson(entry[1]!, levels)]);
      }
    }
    entries.sort((a: [K, V], b: [K, V]): number => keyCodec.compare(a[0], b[0]));
    for (let index: number = 1; index < entries.length; index++) {
      if (keyCodec.compare(entries[index - 1]![0], entries[index]![0]) === 0) {
        throw invalidJson('a repeated key');
      }
    }
    return new Map(entries);
  }
}

/** Creates the codec of a map of the `key` to the `value`. */
export function map<K, KV, V, VV>(key: Elem<K, KV>, value: Elem<V, VV>): Codec<Map<K, V>, MapView<K, VV, KV>> {
  return new MapCodec(key, value);
}

/**
 * The codec of an optional value, which is `null` when it is absent.
 *
 * - A present value has a 1 byte before it.
 * - An absent value is a 0 byte, and zeros in the place of a fixed-size value.
 * - An enum or a variant has no presence byte: an absent one is zeros or no bytes, unlike a value.
 * - An optional value of an optional type is an array of zero or one values, natively and in JSON.
 */
class OptionCodec<T, V> implements Codec<T | null, V | null> {
  readonly kind: 'option' = 'option';

  /** The base, or the function that gets it. */
  private readonly elem: Elem<T, V>;

  /** The codec of the base type, once it is resolved. */
  private codec: Codec<T, V> | undefined;

  /** Creates a new codec of an optional value of the `base`. */
  constructor(base: Elem<T, V>) {
    this.elem = base;
  }

  /** Gets the codec of the base type. */
  private get base(): Codec<T, V> {
    return (this.codec ??= resolve(this.elem));
  }

  get size(): number {
    const base: Codec<T> = this.base;
    if (base.kind === 'enum' || base.kind === 'variant' || base.size < 0) {
      return base.size;
    }
    return 1 + base.size;
  }

  write(w: Writer, value: T | null, levels: number): void {
    const base: Codec<T> = this.base;
    const present: boolean = value !== null && value !== undefined;
    if (base.kind === 'enum' || base.kind === 'variant') {
      if (present) {
        base.write(w, value!, levels);
      } else if (base.kind === 'enum') {
        w.reserve(2);
      }
      return;
    }
    if (present) {
      w.byte(1);
      base.write(w, unwrap(base, value!), levels);
    } else {
      w.byte(0);
      if (base.size > 0) {
        w.reserve(base.size);
      }
    }
  }

  read(r: Reader, start: number, end: number, levels: number): T | null {
    const base: Codec<T> = this.base;
    if (base.kind === 'enum') {
      return r.u16(start) === 0 ? null : base.read(r, start, end, levels);
    }
    if (base.kind === 'variant') {
      return start === end ? null : base.read(r, start, end, levels);
    }
    return this.isPresent(r, start, end) ? wrap(base, base.read(r, start + 1, end, levels)) : null;
  }

  check(r: Reader, start: number, end: number, levels: number): void {
    const base: Codec<T> = this.base;
    if (base.kind === 'enum') {
      if (r.u16(start) !== 0) {
        base.check(r, start, end, levels);
      }
    } else if (base.kind === 'variant') {
      if (start !== end) {
        base.check(r, start, end, levels);
      }
    } else if (this.isPresent(r, start, end)) {
      base.check(r, start + 1, end, levels);
    }
  }

  /** Checks the presence byte at the `start`, and the zeros after it when it is 0, and gets if it is 1. */
  private isPresent(r: Reader, start: number, end: number): boolean {
    if (start === end) {
      throw tooShort(1, 0);
    }
    switch (r.bytes[start]) {
      case 0:
        if (this.base.size > 0) {
          r.absent(start + 1, this.base.size);
        } else {
          r.empty(start + 1, end);
        }
        return false;
      case 1:
        return true;
      default:
        throw invalid('InvalidOptional');
    }
  }

  view(r: Reader, start: number, end: number): V | null {
    const base: Codec<T, V> = this.base;
    if (base.kind === 'enum') {
      return r.u16(start) === 0 ? null : base.view(r, start, end);
    }
    if (base.kind === 'variant') {
      return start === end ? null : base.view(r, start, end);
    }
    return r.bytes[start] === 0 ? null : wrap(base, base.view(r, start + 1, end));
  }

  compare(a: T | null, b: T | null): number {
    if (a === null || a === undefined) {
      return b === null || b === undefined ? 0 : -1;
    }
    if (b === null || b === undefined) {
      return 1;
    }
    const base: Codec<T> = this.base;
    return base.compare(unwrap(base, a), unwrap(base, b));
  }

  toJson(value: T | null): string {
    const base: Codec<T> = this.base;
    if (base.kind === 'option') {
      return value === null || value === undefined ? '[]' : '[' + base.toJson(unwrap(base, value)) + ']';
    }
    return value === null || value === undefined ? 'null' : base.toJson(value);
  }

  readJson(json: Json, levels: number): T | null {
    const base: Codec<T> = this.base;
    if (base.kind === 'option') {
      if (!Array.isArray(json) || json.length > 1) {
        throw invalidJson(`expected an array of zero or one values, got ${jsonType(json)}`);
      }
      return json.length === 0 ? null : wrap(base, base.readJson(json[0]!, levels));
    }
    return json === null ? null : base.readJson(json, levels);
  }
}

/** Gets the value of the `base` type from the `value`, in an array when the `base` is optional. */
function unwrap<T>(base: Codec<T>, value: T): T {
  if (base.kind !== 'option') {
    return value;
  }
  if (!Array.isArray(value) || value.length !== 1) {
    throw invalidValue('an optional value of an optional type as an array of one value');
  }
  return value[0] as T;
}

/** Gets the `value` of the `base` type, in an array when the `base` is optional. */
function wrap<T>(base: Codec<unknown>, value: T): T {
  return base.kind === 'option' ? ([value] as T) : value;
}

/** Creates the codec of an optional value of the `base`, which isn't optional. */
export function option<T, V>(base: Elem<T, V>): Codec<T | null, V | null> {
  return new OptionCodec(base);
}

/** Creates the codec of an option of the optional `base`, as an array of zero or one values. */
export function nestedOption<T, V>(base: Elem<T | null, V | null>): Codec<[T | null] | null, [V | null] | null> {
  return new OptionCodec(base) as unknown as Codec<[T | null] | null, [V | null] | null>;
}
