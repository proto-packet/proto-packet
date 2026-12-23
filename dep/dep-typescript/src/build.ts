/**
 * The builders: a native value that holds mapped lists, sets and maps of the program's own elements.
 *
 * - A native value is already a builder, since it holds its strings, bytes and nested values as they are.
 * - Where it holds a list, a set or a map, it can hold a mapped one instead, so no collection is made.
 * - A mapped collection is the elements of the program and a function that maps each to its value.
 * - {@link Build} is the type of such a value, which `encode`, `from` and the setters of a buf take.
 *
 * @module
 */

import { invalidValue } from './error.ts';

/** The elements of the program: an array, a `Set`, a `Map` or another iterable with its size. */
export type Elements<S> = Iterable<S> & object & ({ readonly length: number } | { readonly size: number });

/**
 * A native value, or a builder of one, whose lists, sets and maps can be mapped from other elements.
 *
 * - The unknown fields of a message are as they are.
 * - The elements of a set and the keys of a map are native values.
 */
export type Build<T> = T extends Uint8Array | string | number | bigint | boolean | null | undefined
  ? T
  : T extends [infer E]
    ? [Build<E>]
    : T extends (infer E)[]
      ? Build<E>[] | MappedList<Build<E>>
      : T extends Set<infer E>
        ? Set<E> | MappedSet<E>
        : T extends Map<infer K, infer V>
          ? Map<K, V> | MappedMap<K, Build<V>>
          : { [P in keyof T]: P extends '$unknown' ? T[P] : Build<T[P]> };

/** Gets the number of the `elements`. */
function sizeOf(elements: Elements<unknown>): number {
  if (typeof elements !== 'object' || elements === null) {
    throw invalidValue('elements with their length or size');
  }
  const size: unknown = 'length' in elements ? elements.length : elements.size;
  if (typeof size !== 'number') {
    throw invalidValue('elements with their length or size');
  }
  return size;
}

/**
 * Maps each of the `elements` with the `map` function, and checks their number is the `size`.
 *
 * - The `map` function gets each element with its index.
 */
function* mapped<S, T>(elements: Iterable<S>, map: (element: S, index: number) => T, size: number): Generator<T> {
  let index: number = 0;
  for (const element of elements) {
    if (index === size) {
      throw invalidValue(`${size} elements, as many as the size of the elements`);
    }
    yield map(element, index++);
  }
  if (index !== size) {
    throw invalidValue(`${size} elements, as many as the size of the elements`);
  }
}

/**
 * A list of the program's elements, each mapped to the value of the list.
 *
 * - The elements are mapped when the list is written, so the values aren't collected first.
 * - It is the value of a list or an array of a builder. (ex: `points: pp.mapList(rows, toPoint)`)
 */
export class MappedList<T> implements Iterable<T> {
  /** The number of elements. */
  readonly length: number;

  /** The elements of the program. */
  private readonly source: Iterable<unknown>;

  /** The function that maps an element to its value. */
  private readonly mapper: (element: unknown, index: number) => T;

  /** Creates a new list of the `elements`, which the `map` function maps to their values. */
  constructor(elements: Elements<unknown>, map: (element: unknown, index: number) => T) {
    this.length = sizeOf(elements);
    this.source = elements;
    this.mapper = map;
  }

  [Symbol.iterator](): Iterator<T> {
    return mapped(this.source, this.mapper, this.length);
  }
}

/**
 * A set of the program's elements, each mapped to an element of the set.
 *
 * - The mapped elements must be in the order of their type, and two can't be equal.
 * - So a mapped set isn't sorted when it is written, which a native `Set` is.
 */
export class MappedSet<T> implements Iterable<T> {
  /** The number of elements. */
  readonly size: number;

  /** The elements of the program. */
  private readonly source: Iterable<unknown>;

  /** The function that maps an element to an element of the set. */
  private readonly mapper: (element: unknown, index: number) => T;

  /** Creates a new set of the `elements`, which the `map` function maps to the elements of the set. */
  constructor(elements: Elements<unknown>, map: (element: unknown, index: number) => T) {
    this.size = sizeOf(elements);
    this.source = elements;
    this.mapper = map;
  }

  [Symbol.iterator](): Iterator<T> {
    return mapped(this.source, this.mapper, this.size);
  }
}

/**
 * A map of the program's entries, each mapped to a key and a value of the map.
 *
 * - The keys must be in the order of their type, and two can't be equal.
 * - So a mapped map isn't sorted when it is written, which a native `Map` is.
 * - Each entry is mapped twice when the map is written: once for the keys, and once for the values.
 */
export class MappedMap<K, V> implements Iterable<[K, V]> {
  /** The number of entries. */
  readonly size: number;

  /** The entries of the program. */
  private readonly source: Iterable<unknown>;

  /** The function that maps an entry to its key and its value. */
  private readonly mapper: (entry: unknown, index: number) => [K, V];

  /** Creates a new map of the `entries`, which the `map` function maps to their keys and values. */
  constructor(entries: Elements<unknown>, map: (entry: unknown, index: number) => [K, V]) {
    this.size = sizeOf(entries);
    this.source = entries;
    this.mapper = map;
  }

  [Symbol.iterator](): Iterator<[K, V]> {
    return mapped(this.source, this.mapper, this.size);
  }
}

/** Checks the `value` is an array or a mapped list, and gets it. */
export function checkList<T>(value: T[] | MappedList<T>, expected: string): T[] | MappedList<T> {
  if (!(Array.isArray(value) || value instanceof MappedList)) {
    throw invalidValue(expected);
  }
  return value;
}

/** Creates a list of the `elements`, each mapped to its value by the `map` function. */
export function mapList<S, T>(elements: Elements<S>, map: (element: S, index: number) => T): MappedList<T> {
  return new MappedList(elements, map as (element: unknown, index: number) => T);
}

/** Creates a set of the `elements`, each mapped by the `map` function to an element in order. */
export function mapSet<S, T>(elements: Elements<S>, map: (element: S, index: number) => T): MappedSet<T> {
  return new MappedSet(elements, map as (element: unknown, index: number) => T);
}

/** Creates a map of the `entries`, each mapped by the `map` function to a key in order and its value. */
export function mapMap<S, K, V>(entries: Elements<S>, map: (entry: S, index: number) => [K, V]): MappedMap<K, V> {
  return new MappedMap(entries, map as (entry: unknown, index: number) => [K, V]);
}
