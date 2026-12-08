/**
 * The codecs of lists, arrays, sets, maps & optional values, of the codecs of their elements.
 *
 * - The codec of an element is resolved on first use, so it can be a type that isn't defined yet.
 * - A set is a `Set` & a map is a `Map`, written in the order of their type.
 * - A set & a map are checked to have no equal elements.
 *
 * @module
 */

import { type Codec, type Elem, resolve } from './codec.ts';
import { invalid, invalidJson, invalidValue, tooShort } from './error.ts';
import { type Json, JsonObject, jsonType, stringJson } from './json.ts';
import type { Reader } from './reader.ts';
import { bitset, boolsJson, checkBools, readBits, readBools, writeBits } from './scalars.ts';
import type { Writer } from './writer.ts';

/** Checks the `value` is an array, of the `len` when there is one, & gets it. */
function checkArray<T>(value: T[], len?: number): T[] {
  if (!Array.isArray(value)) {
    throw invalidValue('an array');
  }
  if (len !== undefined && value.length !== len) {
    throw invalidValue(`an array of ${len} elements`);
  }
  return value;
}

/** Compares the lists `a` & `b` by their elements with the `codec`, where a prefix is first. */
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
 * Writes the `values` with the `codec` after their end list, & their `count` when it `isCounted`.
 *
 * - Each end is from the start of the end list, which is after the count.
 */
function writeEnded<T>(w: Writer, codec: Codec<T>, values: T[], levels: number, isCounted: boolean): void {
  const start: number = w.length;
  if (isCounted) {
    const offset: number = w.reserve(4);
    w.view.setUint32(offset, values.length, true);
  }
  const ends: number = w.reserve(4 * (values.length - 1));
  for (let index: number = 0; index < values.length; index++) {
    codec.write(w, values[index]!, levels);
    if (index + 1 < values.length) {
      w.setEnd(ends + 4 * index, ends);
    }
  }
  w.checkLen(start);
}

/** Reads the `count` of values with the `codec`, from their end list at `start` to the `end`. */
function readEnded<T>(r: Reader, codec: Codec<T>, start: number, end: number, count: number, levels: number): T[] {
  const size: number = 4 * (count - 1);
  if (end - start < size) {
    throw tooShort(size, end - start);
  }
  r.ends(start, end, count - 1);
  const values: T[] = new Array<T>(count);
  let from: number = start + size;
  for (let index: number = 0; index < count; index++) {
    const to: number = index + 1 < count ? r.end(start, index) : end;
    if (codec.size >= 0) {
      r.exact(from, to, codec.size);
    }
    values[index] = codec.read(r, from, to, levels);
    from = to;
  }
  return values;
}

/** The way the values of a list or an array are stored. */
type Storage = 'bits' | 'packed' | 'none' | 'ended';

/** Gets the way the values of the `codec` are stored in a list or an array. */
function storage(codec: Codec<unknown>): Storage {
  if (codec.kind === 'bool') {
    return 'bits';
  }
  if (codec.size > 0) {
    return 'packed';
  }
  return codec.size === 0 ? 'none' : 'ended';
}

/**
 * The codec of a list.
 *
 * - The values of a fixed-size type are back to back, & the count is the length over the size.
 * - The values of a `bool` are a bitset.
 * - The values of a variable-size type, or of a type of no size, have their count & end list.
 */
class ListCodec<T> implements Codec<T[]> {
  readonly size: number = -1;

  /** The element, or the function that gets it. */
  private readonly elem: Elem<T>;

  /** The codec of the elements, once it is resolved. */
  private codec: Codec<T> | undefined;

  /** Creates a new codec of a list of the `elem`. */
  constructor(elem: Elem<T>) {
    this.elem = elem;
  }

  /** Gets the codec of the elements. */
  private get element(): Codec<T> {
    return (this.codec ??= resolve(this.elem));
  }

  write(w: Writer, value: T[], levels: number): void {
    const codec: Codec<T> = this.element;
    checkArray(value);
    if (value.length === 0) {
      return;
    }
    switch (storage(codec)) {
      case 'bits':
        writeBits(w, checkBools(value as boolean[]), true);
        return;
      case 'packed':
        for (const element of value) {
          codec.write(w, element, levels);
        }
        return;
      default:
        writeEnded(w, codec, value, levels, true);
    }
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
      if ((end - start) % size !== 0) {
        throw invalid('InvalidList');
      }
      const values: T[] = new Array<T>((end - start) / size);
      for (let index: number = 0; index < values.length; index++) {
        values[index] = codec.read(r, start + index * size, start + index * size + size, levels);
      }
      return values;
    }
    if (end - start < 4) {
      throw tooShort(4, end - start);
    }
    const count: number = r.u32(start);
    if (count === 0) {
      throw invalid('InvalidList');
    }
    return readEnded(r, codec, start + 4, end, count, levels);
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
export function list<T>(elem: Elem<T>): Codec<T[]> {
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
class ArrayCodec<T> implements Codec<T[]> {
  /** The length. */
  readonly len: number;

  /** The element, or the function that gets it. */
  private readonly elem: Elem<T>;

  /** The codec of the elements, once it is resolved. */
  private codec: Codec<T> | undefined;

  /** Creates a new codec of an array of the `len` of the `elem`. */
  constructor(elem: Elem<T>, len: number) {
    this.elem = elem;
    this.len = len;
  }

  /** Gets the codec of the elements. */
  private get element(): Codec<T> {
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
    const codec: Codec<T> = this.element;
    checkArray(value, this.len);
    switch (storage(codec)) {
      case 'bits':
        writeBits(w, checkBools(value as boolean[]), false);
        return;
      case 'ended':
        writeEnded(w, codec, value, levels, false);
        return;
      default:
        for (const element of value) {
          codec.write(w, element, levels);
        }
    }
  }

  read(r: Reader, start: number, end: number, levels: number): T[] {
    const codec: Codec<T> = this.element;
    const len: number = this.len;
    switch (storage(codec)) {
      case 'bits': {
        r.exact(start, end, Math.ceil(len / 8));
        if (len % 8 !== 0) {
          r.unused(end - 1, len % 8);
        }
        return readBits(r, start, len) as T[];
      }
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

  compare(a: T[], b: T[]): number {
    return compareLists(this.element, a, b);
  }

  toJson(value: T[]): string {
    return listJson(this.element, checkArray(value, this.len));
  }

  readJson(json: Json, levels: number): T[] {
    const values: T[] = readList(this.element, json, levels);
    if (values.length !== this.len) {
      throw invalidJson(`expected an array of ${this.len} elements, got ${values.length}`);
    }
    return values;
  }
}

/** Creates the codec of an array of the `len` of the `elem`. */
export function array<T>(elem: Elem<T>, len: number): Codec<T[]> {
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
 * The codec of a set, which is stored as the list of its values in their order.
 *
 * - The values are written in their order, & two that are equal in it can't be written.
 */
class SetCodec<T> implements Codec<Set<T>> {
  readonly size: number = -1;

  /** The list of the values. */
  private readonly list: ListCodec<T>;

  /** The element, or the function that gets it. */
  private readonly elem: Elem<T>;

  /** The codec of the elements, once it is resolved. */
  private codec: Codec<T> | undefined;

  /** Creates a new codec of a set of the `elem`. */
  constructor(elem: Elem<T>) {
    this.elem = elem;
    this.list = new ListCodec(elem);
  }

  /** Gets the codec of the elements. */
  private get element(): Codec<T> {
    return (this.codec ??= resolve(this.elem));
  }

  write(w: Writer, value: Set<T>, levels: number): void {
    this.list.write(w, sortedSet(this.element, value), levels);
  }

  read(r: Reader, start: number, end: number, levels: number): Set<T> {
    const values: T[] = this.list.read(r, start, end, levels);
    if (!isStrictlyIncreasing(this.element, values)) {
      throw invalid('InvalidSet');
    }
    return new Set(values);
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
export function set<T>(elem: Elem<T>): Codec<Set<T>> {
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

/**
 * The codec of a map, stored as the end of its keys, the list of its keys & the array of values.
 *
 * - The keys are written in their order, & two that are equal in it can't be written.
 * - The JSON is an object when the keys are text, & else a list of `[key, value]` entries.
 */
class MapCodec<K, V> implements Codec<Map<K, V>> {
  readonly size: number = -1;

  /** The key, or the function that gets it. */
  private readonly keyElem: Elem<K>;

  /** The value, or the function that gets it. */
  private readonly valueElem: Elem<V>;

  /** The codecs of the keys & the values, once they are resolved. */
  private codecs: [Codec<K>, Codec<V>] | undefined;

  /** The list of the keys. */
  private readonly keys: ListCodec<K>;

  /** Creates a new codec of a map of the `key` to the `value`. */
  constructor(key: Elem<K>, value: Elem<V>) {
    this.keyElem = key;
    this.valueElem = value;
    this.keys = new ListCodec(key);
  }

  /** Gets the codecs of the keys & the values. */
  private get elements(): [Codec<K>, Codec<V>] {
    return (this.codecs ??= [resolve(this.keyElem), resolve(this.valueElem)]);
  }

  write(w: Writer, value: Map<K, V>, levels: number): void {
    const [keyCodec, valueCodec]: [Codec<K>, Codec<V>] = this.elements;
    const entries: [K, V][] = sortedEntries(keyCodec, value);
    if (entries.length === 0) {
      return;
    }
    const start: number = w.reserve(4);
    this.keys.write(
      w,
      entries.map((entry: [K, V]): K => entry[0]),
      levels,
    );
    w.setEnd(start, start);
    new ArrayCodec(valueCodec, entries.length).write(
      w,
      entries.map((entry: [K, V]): V => entry[1]),
      levels,
    );
  }

  read(r: Reader, start: number, end: number, levels: number): Map<K, V> {
    const [keyCodec, valueCodec]: [Codec<K>, Codec<V>] = this.elements;
    if (start === end) {
      return new Map();
    }
    if (end - start < 4) {
      throw tooShort(4, end - start);
    }
    const keysEnd: number = r.u32(start);
    if (keysEnd <= 4 || keysEnd > end - start) {
      throw invalid('InvalidMap');
    }
    const keys: K[] = this.keys.read(r, start + 4, start + keysEnd, levels);
    const values: ArrayCodec<V> = new ArrayCodec(valueCodec, keys.length);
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
export function map<K, V>(key: Elem<K>, value: Elem<V>): Codec<Map<K, V>> {
  return new MapCodec(key, value);
}

/**
 * The codec of an optional value, which is `null` when it is absent.
 *
 * - A present value has a 1 byte before it.
 * - An absent value is a 0 byte, & zeros in the place of a fixed-size value.
 * - An enum or a variant has no presence byte: an absent one is zeros or no bytes, unlike a value.
 * - An optional value of an optional type is an array of zero or one values, natively & in JSON.
 */
class OptionCodec<T> implements Codec<T | null> {
  readonly kind: 'option' = 'option';

  /** The base, or the function that gets it. */
  private readonly elem: Elem<T>;

  /** The codec of the base type, once it is resolved. */
  private codec: Codec<T> | undefined;

  /** Creates a new codec of an optional value of the `base`. */
  constructor(base: Elem<T>) {
    this.elem = base;
  }

  /** Gets the codec of the base type. */
  private get base(): Codec<T> {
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
    if (start === end) {
      throw tooShort(1, 0);
    }
    switch (r.bytes[start]) {
      case 0:
        if (base.size > 0) {
          r.absent(start + 1, base.size);
        } else {
          r.empty(start + 1, end);
        }
        return null;
      case 1:
        return wrap(base, base.read(r, start + 1, end, levels));
      default:
        throw invalid('InvalidOptional');
    }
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
function wrap<T>(base: Codec<T>, value: T): T {
  return base.kind === 'option' ? ([value] as T) : value;
}

/** Creates the codec of an optional value of the `base`, which isn't optional. */
export function option<T>(base: Elem<T>): Codec<T | null> {
  return new OptionCodec(base);
}

/** Creates the codec of an option of the optional `base`, as an array of zero or one values. */
export function nestedOption<T>(base: Elem<T | null>): Codec<[T | null] | null> {
  return new OptionCodec(base) as unknown as Codec<[T | null] | null>;
}
