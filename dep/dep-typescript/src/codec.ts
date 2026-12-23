import type { Json } from './json.ts';
import type { Reader } from './reader.ts';
import type { Writer } from './writer.ts';

/**
 * The codec of a type: how its values are written, read, viewed and ordered, in bytes and in JSON.
 *
 * - The generated code uses the codecs of the runtime for the types that a schema doesn't declare.
 * - The `levels` are the levels left for a value: a struct, a message or a variant needs one.
 * - The view of a value `V` reads it from its bytes: a ref, a lazy list, or the value of a scalar.
 */
export interface Codec<T, V = unknown> {
  /** The size of a fixed-size value, or -1 when the values are variable-size. */
  readonly size: number;

  /**
   * The kind of the values, which a list, an array or an optional value of them stores another way.
   *
   * - A `bool` is a bit in a list or an array.
   * - An enum or a variant has no presence byte in an optional value.
   * - An optional value of an optional type is an array of zero or one values.
   */
  readonly kind?: 'bool' | 'enum' | 'variant' | 'option' | undefined;

  /** The text of a value as the key of a JSON object, when the type has one. (ex: a `u32`) */
  readonly key?: KeyText<T> | undefined;

  /** Writes the `value`, which is checked to be a value of the type. */
  write(w: Writer, value: T, levels: number): void;

  /** Reads a value from the `start` to the `end`, which is checked to be its only encoding. */
  read(r: Reader, start: number, end: number, levels: number): T;

  /** Checks the bytes from the `start` to the `end` are the only encoding of a value, like `read`. */
  check(r: Reader, start: number, end: number, levels: number): void;

  /** Gets the view of the value from the `start` to the `end`, whose bytes are checked. */
  view(r: Reader, start: number, end: number): V;

  /** Compares the values `a` and `b` in the order of the type. */
  compare(a: T, b: T): number;

  /** Gets the JSON text of the `value`. */
  toJson(value: T): string;

  /** Reads a value from the `json`. */
  readJson(json: Json, levels: number): T;
}

/** The text of a value as the key of a JSON object. */
export interface KeyText<T> {
  /** Gets the text of the `value`. */
  text(value: T): string;

  /** Parses a value from its `text`. */
  parse(text: string): T;
}

/**
 * A codec, or a function that gets it, for a type declared in a schema.
 *
 * - The function gets a codec that may not be defined yet when it is passed.
 */
export type Elem<T, V = unknown> = Codec<T, V> | (() => Codec<T, V>);

/** Gets the codec of the `elem`. */
export function resolve<T, V>(elem: Elem<T, V>): Codec<T, V> {
  return typeof elem === 'function' ? elem() : elem;
}
