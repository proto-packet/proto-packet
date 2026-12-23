/**
 * The JSON values a reader reads, which keep the text of each number and the order of each key.
 *
 * - The parser takes the JSON that Rust's `serde_json` takes, so every language reads it the same.
 * - A number keeps its text, so a 64-bit integer or a float loses nothing before its type reads it.
 *
 * @module
 */

import { invalidJson } from './error.ts';

/** A JSON value. */
export type Json = null | boolean | string | JsonNumber | Json[] | JsonObject;

/** A JSON number, with its text. (ex: `-1.5e3`) */
export class JsonNumber {
  /** The text. */
  readonly text: string;

  /** Creates a new number with the `text`. */
  constructor(text: string) {
    this.text = text;
  }

  /** Checks if the number is an integer, with no fraction and no exponent. */
  isInteger(): boolean {
    return !/[.eE]/.test(this.text);
  }
}

/** A JSON object, with its keys and their values in their order, repeated keys too. */
export class JsonObject {
  /** The keys. */
  readonly keys: string[];

  /** The values, with the index of their keys. */
  readonly values: Json[];

  /** Creates a new object with the `keys` and the `values`. */
  constructor(keys: string[], values: Json[]) {
    this.keys = keys;
    this.values = values;
  }
}

/** The most arrays and objects a JSON text nests, as in Rust's `serde_json`. */
const MAX_DEPTH: number = 128;

/**
 * Parses the JSON `text` to its value.
 *
 * - The text is strict JSON, with whitespace around the value.
 * - A string can't have a control character, or an escape of a lone surrogate.
 */
export function parseJson(text: string): Json {
  if (typeof text !== 'string' || !text.isWellFormed()) {
    throw invalidJson('expected text with no lone surrogates');
  }
  const parser: Parser = new Parser(text);
  parser.skipSpace();
  const value: Json = parser.value(0);
  parser.skipSpace();
  if (parser.offset < text.length) {
    throw parser.error('trailing characters');
  }
  return value;
}

/** A parser of JSON text. */
class Parser {
  /** The text. */
  readonly text: string;

  /** The offset of the next character. */
  offset: number;

  /** Creates a new parser of the `text`. */
  constructor(text: string) {
    this.text = text;
    this.offset = 0;
  }

  /** Creates the error with the `message` at the offset. */
  error(message: string): Error {
    return invalidJson(`${message} at offset ${this.offset}`);
  }

  /** Skips the whitespace. */
  skipSpace(): void {
    const text: string = this.text;
    while (this.offset < text.length) {
      const code: number = text.charCodeAt(this.offset);
      if (code !== 32 && code !== 10 && code !== 13 && code !== 9) {
        return;
      }
      this.offset++;
    }
  }

  /** Parses a value, in the `depth` of arrays and objects. */
  value(depth: number): Json {
    const code: number = this.text.charCodeAt(this.offset);
    switch (code) {
      case 123:
        return this.object(depth + 1);
      case 91:
        return this.array(depth + 1);
      case 34:
        return this.string();
      case 116:
        return this.literal('true', true);
      case 102:
        return this.literal('false', false);
      case 110:
        return this.literal('null', null);
      default:
        if (code === 45 || (code >= 48 && code <= 57)) {
          return this.number();
        }
        throw this.error(this.offset < this.text.length ? 'expected a value' : 'unexpected end');
    }
  }

  /** Parses the `literal` with the `value`. */
  literal(literal: string, value: Json): Json {
    if (!this.text.startsWith(literal, this.offset)) {
      throw this.error('expected a value');
    }
    this.offset += literal.length;
    return value;
  }

  /** Parses a number: a minus, an integer with no leading zero, a fraction and an exponent. */
  number(): JsonNumber {
    const text: string = this.text;
    const start: number = this.offset;
    if (text.charCodeAt(this.offset) === 45) {
      this.offset++;
    }
    if (text.charCodeAt(this.offset) === 48) {
      this.offset++;
      if (isDigit(text.charCodeAt(this.offset))) {
        throw this.error('invalid number');
      }
    } else if (!this.digits()) {
      throw this.error('invalid number');
    }
    if (text.charCodeAt(this.offset) === 46) {
      this.offset++;
      if (!this.digits()) {
        throw this.error('invalid number');
      }
    }
    const e: number = text.charCodeAt(this.offset);
    if (e === 101 || e === 69) {
      this.offset++;
      const sign: number = text.charCodeAt(this.offset);
      if (sign === 43 || sign === 45) {
        this.offset++;
      }
      if (!this.digits()) {
        throw this.error('invalid number');
      }
    }
    return new JsonNumber(text.slice(start, this.offset));
  }

  /** Skips a run of digits. Returns if there was one. */
  digits(): boolean {
    const start: number = this.offset;
    while (isDigit(this.text.charCodeAt(this.offset))) {
      this.offset++;
    }
    return this.offset > start;
  }

  /** Parses a string. */
  string(): string {
    const text: string = this.text;
    this.offset++;
    let start: number = this.offset;
    let value: string = '';
    for (;;) {
      if (this.offset >= text.length) {
        throw this.error('unexpected end of a string');
      }
      const code: number = text.charCodeAt(this.offset);
      if (code === 34) {
        value += text.slice(start, this.offset);
        this.offset++;
        return value;
      }
      if (code < 0x20) {
        throw this.error('a control character in a string');
      }
      if (code === 92) {
        value += text.slice(start, this.offset);
        this.offset++;
        value += this.escape();
        start = this.offset;
      } else {
        this.offset++;
      }
    }
  }

  /** Parses the escape after a backslash. */
  escape(): string {
    const code: number = this.text.charCodeAt(this.offset++);
    switch (code) {
      case 34:
        return '"';
      case 92:
        return '\\';
      case 47:
        return '/';
      case 98:
        return '\b';
      case 102:
        return '\f';
      case 110:
        return '\n';
      case 114:
        return '\r';
      case 116:
        return '\t';
      case 117: {
        const unit: number = this.hex4();
        if (unit >= 0xdc00 && unit <= 0xdfff) {
          throw this.error('a lone surrogate in a string');
        }
        if (unit >= 0xd800 && unit <= 0xdbff) {
          if (this.text.charCodeAt(this.offset) !== 92 || this.text.charCodeAt(this.offset + 1) !== 117) {
            throw this.error('a lone surrogate in a string');
          }
          this.offset += 2;
          const low: number = this.hex4();
          if (low < 0xdc00 || low > 0xdfff) {
            throw this.error('a lone surrogate in a string');
          }
          return String.fromCharCode(unit, low);
        }
        return String.fromCharCode(unit);
      }
      default:
        throw this.error('an invalid escape');
    }
  }

  /** Parses the 4 hex digits of a `\u` escape. */
  hex4(): number {
    const digits: string = this.text.slice(this.offset, this.offset + 4);
    if (!/^[0-9a-fA-F]{4}$/.test(digits)) {
      throw this.error('an invalid escape');
    }
    this.offset += 4;
    return parseInt(digits, 16);
  }

  /** Parses an array, in the `depth` of arrays and objects. */
  array(depth: number): Json[] {
    if (depth > MAX_DEPTH) {
      throw this.error('recursion limit exceeded');
    }
    this.offset++;
    const values: Json[] = [];
    this.skipSpace();
    if (this.text.charCodeAt(this.offset) === 93) {
      this.offset++;
      return values;
    }
    for (;;) {
      this.skipSpace();
      values.push(this.value(depth));
      this.skipSpace();
      const code: number = this.text.charCodeAt(this.offset++);
      if (code === 93) {
        return values;
      }
      if (code !== 44) {
        this.offset--;
        throw this.error('expected `,` or `]`');
      }
    }
  }

  /** Parses an object, in the `depth` of arrays and objects. */
  object(depth: number): JsonObject {
    if (depth > MAX_DEPTH) {
      throw this.error('recursion limit exceeded');
    }
    this.offset++;
    const object: JsonObject = new JsonObject([], []);
    this.skipSpace();
    if (this.text.charCodeAt(this.offset) === 125) {
      this.offset++;
      return object;
    }
    for (;;) {
      this.skipSpace();
      if (this.text.charCodeAt(this.offset) !== 34) {
        throw this.error('expected a key');
      }
      object.keys.push(this.string());
      this.skipSpace();
      if (this.text.charCodeAt(this.offset) !== 58) {
        throw this.error('expected `:`');
      }
      this.offset++;
      this.skipSpace();
      object.values.push(this.value(depth));
      this.skipSpace();
      const code: number = this.text.charCodeAt(this.offset++);
      if (code === 125) {
        return object;
      }
      if (code !== 44) {
        this.offset--;
        throw this.error('expected `,` or `}`');
      }
    }
  }
}

/** Checks if the character `code` is an ASCII digit. */
function isDigit(code: number): boolean {
  return code >= 48 && code <= 57;
}

/** Gets the JSON text of the well-formed `text`, as Rust's `serde_json` escapes it. */
export function stringJson(text: string): string {
  return JSON.stringify(text);
}

/** Gets the name of the type of a JSON `value`, for an error. */
export function jsonType(value: Json): string {
  if (value === null) {
    return 'null';
  }
  if (typeof value === 'boolean') {
    return 'a bool';
  }
  if (typeof value === 'string') {
    return 'a string';
  }
  if (value instanceof JsonNumber) {
    return 'a number';
  }
  return Array.isArray(value) ? 'an array' : 'an object';
}
