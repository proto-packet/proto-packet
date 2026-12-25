/**
 * The types declared in a schema: structs, messages, variants and enums.
 *
 * - The generated code writes and reads each struct, message and variant, straight through its fields.
 * - The runtime adds the rest of its codec: its JSON reader, its default order and its API.
 *
 * @module
 */

import type { Build } from './build.ts';
import type { Codec } from './codec.ts';
import { invalid, invalidJson, invalidValue, tooDeep, tooLong, tooShort } from './error.ts';
import { type FieldInfo, isTag, type MessageAccess, messageAccess, type StructAccess, structAccess } from './fields.ts';
import { type Json, JsonNumber, JsonObject, jsonType, parseJson, stringJson } from './json.ts';
import { MAX_LEVELS, Reader } from './reader.ts';
import { type CaseView, type PacketClass, trusted, VariantBuf, VariantRef } from './refs.ts';
import { compareBytes, readBase64 } from './scalars.ts';
import { encodeBase64 } from './text.ts';
import { Writer } from './writer.ts';

/** A field of a message that its type doesn't know, with its tag number and its encoded bytes. */
export interface UnknownField {
  /** The tag number, from 1 to 65,535. */
  readonly tag: number;

  /** The encoded bytes of the value. */
  readonly bytes: Uint8Array;
}

/** A case of a variant that its type doesn't know, with its tag number and its encoded bytes. */
export interface UnknownCase {
  /** The case, which is `null` since its type doesn't know it. */
  readonly case: null;

  /** The tag number, from 1 to 65,535. */
  readonly tag: number;

  /** The encoded bytes of the value. */
  readonly bytes: Uint8Array;
}

/**
 * A field read from JSON: its JSON value, or the bytes of a field read by its tag number.
 *
 * - An absent field is `undefined`.
 */
export type Field = Json | Uint8Array | undefined;

/** A type declared in a schema, with its codec, its API and the views `V` of its values. */
export interface Type<T, V = unknown> extends Codec<T, V> {
  /** Encodes the `value` to its bytes: a native value or a builder. */
  encode(value: T | Build<T>): Uint8Array;

  /** Decodes a value from its `bytes`, which are checked to be its only encoding. */
  decode(bytes: Uint8Array): T;

  /** Reads a value from its JSON `text`. */
  fromJson(text: string): T;

  /** Checks if the values `a` and `b` are equal. */
  equals(a: T, b: T): boolean;
}

/** The definition of a struct, with its refs `R`, which the generated code gives. */
export interface StructDef<T, R> {
  /** The size of a fixed-size struct, or -1 when it is variable-size. */
  readonly size: number;

  /**
   * The schema names of the fields, in declaration order, which are the keys of the JSON object.
   *
   * - A name ends with `?` when its field is optional.
   * - A name ends with `??` when its field is an option of an optional type.
   * - The name of the property is after a `=` when it isn't the schema name. (ex: `item_id?=itemId`)
   * - The JSON `null` of an optional field is absent.
   * - The JSON `null` of an option of an optional type is its value.
   */
  readonly fields: readonly string[];

  /** Writes the `value`. */
  write(w: Writer, value: T, levels: number): void;

  /** Reads a value from the `start` to the `end`. */
  read(r: Reader, start: number, end: number, levels: number): T;

  /** Checks the value from the `start` to the `end`, like `read`. */
  check(r: Reader, start: number, end: number, levels: number): void;

  /** Gets the class of the refs, which is declared after the struct. */
  ref(): { readonly prototype: R };

  /** Compares the values `a` and `b` by their fields, in declaration order. */
  compare(a: T, b: T): number;

  /** Gets the JSON text of the `value`. */
  toJson(value: T): string;

  /** Reads a value from the JSON of its `fields`, in declaration order, with the `levels`. */
  readFields(fields: Field[], levels: number): T;
}

/** A struct, with its codec, its API and its refs `R`. */
export interface Struct<T, R = unknown> extends Type<T, R>, StructAccess<T, R> {
  /** The fields, in declaration order. */
  readonly fields: readonly FieldInfo[];
}

/** The definition of a message, with its refs `R`, which the generated code gives. */
export interface MessageDef<T, R> {
  /**
   * The schema names and the tag numbers of the fields, in declaration order. (ex: `name:1?`)
   *
   * - A field is optional, so each ends with `?`, and with `??` when its type is optional.
   * - The name of the property is after a `=` when it isn't the schema name. (ex: `item_id:1?=itemId`)
   * - The JSON `null` of a field is absent.
   * - The JSON `null` of a field of an optional type is its value.
   */
  readonly fields: readonly string[];

  /** Writes the `value`. */
  write(w: Writer, value: T, levels: number): void;

  /** Reads a value from the `start` to the `end`. */
  read(r: Reader, start: number, end: number, levels: number): T;

  /** Checks the value from the `start` to the `end`, like `read`. */
  check(r: Reader, start: number, end: number, levels: number): void;

  /** Gets the class of the refs, which is declared after the message. */
  ref(): { readonly prototype: R };

  /** Gets the JSON text of the `value`. */
  toJson(value: T): string;

  /** Reads a value from the JSON of its `fields`, in declaration order, with the `levels`. */
  readFields(fields: Field[], levels: number): T;
}

/** A message, with its codec, its API and its refs `R`. */
export interface Message<T, R = unknown> extends Type<T, R>, MessageAccess<T, R> {
  /** The fields, in declaration order. */
  readonly fields: readonly FieldInfo[];

  /** The tag numbers of the fields. */
  readonly tags: ReadonlySet<number>;
}

/** The definition of a variant, which the generated code gives. */
export interface VariantDef<T> {
  /** The schema names and the tag numbers of the cases, in declaration order. (ex: `Circle:1`) */
  readonly cases: readonly string[];

  /** Writes the `value`. */
  write(w: Writer, value: T, levels: number): void;

  /** Reads a value from the `start` to the `end`. */
  read(r: Reader, start: number, end: number, levels: number): T;

  /** Checks the value from the `start` to the `end`, like `read`. */
  check(r: Reader, start: number, end: number, levels: number): void;

  /** Gets the view of the case from the `start` to the `end`, whose bytes are checked. */
  viewCase(r: Reader, start: number, end: number): CaseView;

  /** Gets the JSON text of the `value`. */
  toJson(value: T): string;

  /**
   * Reads the case with the `tag` from the JSON of its value, with the `levels` left for it.
   *
   * - The value is `undefined` when the case is only its name, and bytes when it is read by its tag.
   * - A variant with no cases has none.
   */
  readCase?(tag: number, value: Field, levels: number): T;
}

/** A variant, with its codec, its API, and the classes of its refs `R` and its bufs `B`. */
export interface Variant<T, R = unknown, B = unknown> extends Type<T, R> {
  /** The schema names and the tag numbers of the cases. (see {@link VariantDef.cases}) */
  readonly cases: readonly string[];

  /** The tag numbers of the cases. */
  readonly tags: ReadonlySet<number>;

  /** The class of the refs. */
  readonly Ref: PacketClass<T, R>;

  /** The class of the bufs. */
  readonly Buf: PacketClass<T, B>;

  /** Writes the unknown `value`, whose tag number isn't the tag number of a case. */
  writeUnknown(w: Writer, value: UnknownCase): void;
}

/** An enum, with its codec and its API. */
export interface Enum<T> extends Type<T, T> {
  /** The schema names and the tag numbers of the cases, in declaration order. (ex: `Red:1`) */
  readonly cases: readonly string[];

  /** Gets the tag number of the `value`. */
  tag(value: T): number;

  /** Gets the case with the `tag` number, which is the number when no case has it. */
  fromTag(tag: number): T;
}

/** A field or a case, from its description. (ex: `name:1?`) */
interface Member {
  /** The schema name. */
  readonly name: string;

  /** The tag number, or 0 for a field of a struct. */
  readonly tag: number;

  /** The number of `?` after the name: 0 if required, 1 if optional and 2 if `null` is a value. */
  readonly optional: number;

  /** The name of the property of a field. */
  readonly property: string;
}

/** Parses the `description` of a field or a case. (ex: `name:1?`) */
function member(description: string): Member {
  const match: RegExpExecArray = /^([A-Za-z0-9_]+)(?::([0-9]+))?(\?{0,2})(?:=(.+))?$/.exec(description)!;
  const name: string = match[1]!;
  return { name, tag: Number(match[2] ?? 0), optional: match[3]!.length, property: match[4] ?? name };
}

/** Gets the fields of a struct or a message from its `members`. */
function fieldInfos(members: Member[]): readonly FieldInfo[] {
  return members.map((m: Member): FieldInfo => ({
    name: m.name,
    property: m.property,
    tag: m.tag === 0 ? undefined : m.tag,
    optional: m.optional > 0,
  }));
}

/**
 * Gets the tag number of a JSON `key` of only digits, or `undefined` when it isn't one.
 *
 * - A tag number is from 1 to 65,535, with no leading zeros.
 */
export function parseTag(key: string): number | undefined {
  if (!/^[1-9][0-9]{0,4}$/.test(key)) {
    return undefined;
  }
  const tag: number = Number(key);
  return tag <= 0xffff ? tag : undefined;
}

/** Checks the `levels` left have a level for a struct, a message or a variant. */
export function checkLevels(levels: number): void {
  if (levels < 1) {
    throw tooDeep();
  }
}

/** Checks the `value` of a struct or a message is an object, and the `levels` have one for it. */
export function checkValue(value: object, levels: number): void {
  if (levels < 1) {
    throw tooDeep();
  }
  if (typeof value !== 'object' || value === null) {
    throw invalidValue('an object');
  }
}

/**
 * Checks that the `codec` of the imported type with the `name` has the `size` and the `kind` that the generated code
 * was compiled with.
 *
 * - Throws when the dependency is from another version of its schema.
 */
export function checkDependency(name: string, codec: Codec<unknown>, size: number, kind?: 'enum' | 'variant'): void {
  if (codec.size !== size || codec.kind !== kind) {
    throw new Error(`\`${name}\` is from another version of its schema`);
  }
}

/** The most bytes of a writer that is kept. */
const MAX_KEPT: number = 64 * 1024;

/** The writer that is kept for the next value, since a new buffer takes longer than encoding a small value. */
let kept: Writer | undefined;

/**
 * Encodes the `value` with the `codec`.
 *
 * - The writer is taken while it is written to, since the value can have a getter that encodes another one.
 */
export function encode<T>(codec: Codec<T>, value: T): Uint8Array {
  const w: Writer = kept ?? new Writer(1024);
  kept = undefined;
  codec.write(w, value, MAX_LEVELS);
  const bytes: Uint8Array = w.finish();
  if (w.bytes.length <= MAX_KEPT) {
    w.clear();
    kept = w;
  }
  return bytes;
}

/** Decodes a value of the `codec` from its `bytes`, with the `levels` left for it. */
export function decode<T>(codec: Codec<T>, bytes: Uint8Array, levels: number = MAX_LEVELS): T {
  if (!(bytes instanceof Uint8Array)) {
    throw invalidValue('a Uint8Array');
  }
  const r: Reader = new Reader(bytes);
  if (codec.size >= 0) {
    r.exact(0, bytes.length, codec.size);
  }
  return codec.read(r, 0, bytes.length, levels);
}

/**
 * Reads the field of the `codec` from its JSON `value`.
 *
 * - A field read by its tag number is read from its bytes.
 *
 * - The bytes are decoded with the `levels` that are left, as the JSON would be read.
 */
export function field<T>(codec: Codec<T>, value: Field, levels: number): T | undefined {
  if (value === undefined) {
    return undefined;
  }
  return value instanceof Uint8Array ? decode(codec, value, levels) : codec.readJson(value, levels);
}

/** Reads the required field of the `codec` from its JSON `value`, which is present. */
export function required<T>(codec: Codec<T>, value: Field, levels: number): T {
  return field(codec, value, levels)!;
}

/** Compares the optional values `a` and `b` with the `codec`, where an absent value is first. */
export function compareOptional<T>(codec: Codec<T>, a: T | undefined, b: T | undefined): number {
  if (a === undefined) {
    return b === undefined ? 0 : -1;
  }
  return b === undefined ? 1 : codec.compare(a, b);
}

/**
 * Creates the API of the `codec` of a type declared in a schema.
 *
 * - The order of a message or a variant is the order of its bytes, when its `compare` isn't given.
 */
function api<T, V>(codec: Omit<Codec<T, V>, 'compare'> & { compare?: (a: T, b: T) => number }): Type<T, V> {
  const compare = codec.compare ?? ((a: T, b: T): number => compareBytes(encode(type, a), encode(type, b)));
  const type: Type<T, V> = {
    ...codec,
    compare,
    encode: (value: T | Build<T>): Uint8Array => encode(type, value as T),
    decode: (bytes: Uint8Array): T => decode(type, bytes),
    fromJson: (text: string): T => type.readJson(parseJson(text), MAX_LEVELS),
    equals: (a: T, b: T): boolean => compare(a, b) === 0,
  };
  return type;
}

/** Creates a struct from its definition, which the generated code gives. */
export function struct<T, R>(def: StructDef<NoInfer<T>, R>): Struct<T, R> {
  const members: Member[] = def.fields.map(member);
  const fields: readonly FieldInfo[] = fieldInfos(members);
  const indexes: Map<string, number> = new Map(
    members.map((m: Member, index: number): [string, number] => [m.name, index]),
  );
  return {
    ...api<T, R>({
      size: def.size,
      write: def.write,
      read: def.read,
      check: def.check,
      view: (r: Reader, start: number, end: number): R => trusted(def.ref().prototype, r, start, end),
      compare: def.compare,
      toJson: def.toJson,
      readJson: (json: Json, levels: number): T => {
        checkLevels(levels);
        return def.readFields(structFields(json, members, indexes), levels - 1);
      },
    }),
    ...structAccess<T, R>(fields),
    fields,
  };
}

/**
 * Gets the JSON values of the fields of a struct from its `json`, in declaration order.
 *
 * - A struct is an object of its fields by name, and an unknown name is skipped.
 * - A struct is also an array of its fields in declaration order, as Rust's `serde` reads it.
 */
function structFields(json: Json, members: Member[], indexes: Map<string, number>): Field[] {
  const fields: Field[] = new Array<Field>(members.length);
  if (Array.isArray(json)) {
    if (json.length !== members.length) {
      throw invalidJson(`expected an array of ${members.length} fields, got ${json.length}`);
    }
    for (let index: number = 0; index < members.length; index++) {
      const value: Json = json[index]!;
      const optional: number = members[index]!.optional;
      if (optional === 1) {
        fields[index] = value === null ? undefined : value;
      } else if (optional === 2) {
        if (!Array.isArray(value) || value.length > 1) {
          throw invalidJson(`expected an array of zero or one values, got ${jsonType(value)}`);
        }
        fields[index] = value[0];
      } else {
        fields[index] = value;
      }
    }
    return fields;
  }
  if (!(json instanceof JsonObject)) {
    throw invalidJson(`expected a struct, got ${jsonType(json)}`);
  }
  const seen: Uint8Array = new Uint8Array(members.length);
  for (let index: number = 0; index < json.keys.length; index++) {
    const key: string = json.keys[index]!;
    const at: number | undefined = indexes.get(key);
    if (at !== undefined) {
      setField(fields, seen, at, members[at]!, json.values[index]!);
    }
  }
  for (let index: number = 0; index < members.length; index++) {
    if (members[index]!.optional === 0 && fields[index] === undefined) {
      throw invalidJson(`missing field \`${members[index]!.name}\``);
    }
  }
  return fields;
}

/**
 * Sets the field at the `index` to its JSON `value`.
 *
 * - A field read by its tag number is set to its bytes.
 * - A repeated field is rejected even when either value is `null`.
 */
function setField(fields: Field[], seen: Uint8Array, index: number, m: Member, value: Field): void {
  if (seen[index] !== 0) {
    throw invalidJson(`duplicate field \`${m.name}\``);
  }
  seen[index] = 1;
  if (value === null && m.optional === 1) {
    return;
  }
  fields[index] = value;
}

/** Creates a message from its definition, which the generated code gives. */
export function message<T, R>(def: MessageDef<NoInfer<T>, R>): Message<T, R> {
  const members: Member[] = def.fields.map(member);
  const fields: readonly FieldInfo[] = fieldInfos(members);
  const indexes: Map<string, number> = new Map(
    members.map((m: Member, index: number): [string, number] => [m.name, index]),
  );
  const byTag: Map<number, number> = new Map(
    members.map((m: Member, index: number): [number, number] => [m.tag, index]),
  );
  const tags: ReadonlySet<number> = new Set(byTag.keys());
  return {
    ...api<T, R>({
      size: -1,
      write: def.write,
      read: def.read,
      check: def.check,
      view: (r: Reader, start: number, end: number): R => trusted(def.ref().prototype, r, start, end),
      toJson: def.toJson,
      readJson: (json: Json, levels: number): T => {
        checkLevels(levels);
        if (!(json instanceof JsonObject)) {
          throw invalidJson(`expected a message, got ${jsonType(json)}`);
        }
        const fields: Field[] = new Array<Field>(members.length);
        const seen: Uint8Array = new Uint8Array(members.length);
        const unknown: UnknownField[] = [];
        for (let index: number = 0; index < json.keys.length; index++) {
          const key: string = json.keys[index]!;
          const value: Json = json.values[index]!;
          const at: number | undefined = indexes.get(key);
          if (at !== undefined) {
            setField(fields, seen, at, members[at]!, value);
            continue;
          }
          const tag: number | undefined = parseTag(key);
          if (tag === undefined) {
            continue;
          }
          const bytes: Uint8Array = readBase64(value);
          const known: number | undefined = byTag.get(tag);
          if (known !== undefined) {
            setField(fields, seen, known, members[known]!, bytes);
          } else {
            unknown.push({ tag, bytes });
          }
        }
        if (unknown.length > 1) {
          unknown.sort((a: UnknownField, b: UnknownField): number => a.tag - b.tag);
          for (let index: number = 1; index < unknown.length; index++) {
            if (unknown[index - 1]!.tag === unknown[index]!.tag) {
              throw invalidJson(`a repeated field \`${unknown[index]!.tag}\``);
            }
          }
        }
        return presentFields(def.readFields(fields, levels - 1), unknown);
      },
    }),
    ...messageAccess<T, R>(fields),
    fields,
    tags,
  };
}

/** Gets the present fields of the message `read` from JSON, and its `unknown` fields if any. */
function presentFields<T>(read: T, unknown: UnknownField[]): T {
  const value: Record<string, unknown> = {};
  for (const [key, field] of Object.entries(read as Record<string, unknown>)) {
    if (field !== undefined) {
      value[key] = field;
    }
  }
  if (unknown.length > 0) {
    value['$unknown'] = unknown.sort((a: UnknownField, b: UnknownField): number => a.tag - b.tag);
  }
  return value as T;
}

/**
 * Checks the `unknown` fields of a message whose fields have the `tags`.
 *
 * - The fields are returned in the order of their tags.
 *
 * - An unknown field has a tag number that no field has, and no two have the same one.
 */
export function unknownFields(unknown: UnknownField[] | undefined, tags: ReadonlySet<number>): UnknownField[] {
  if (unknown === undefined) {
    return [];
  }
  if (!Array.isArray(unknown)) {
    throw invalidValue('an array of unknown fields');
  }
  let sorted: UnknownField[] = unknown;
  for (let index: number = 0; index < unknown.length; index++) {
    const field: UnknownField = unknown[index]!;
    if (typeof field !== 'object' || field === null || !(field.bytes instanceof Uint8Array)) {
      throw invalidValue('an unknown field with its tag number & its bytes');
    }
    if (!isTag(field.tag) || tags.has(field.tag)) {
      throw invalidValue('an unknown field with a tag number no field has');
    }
    if (index > 0 && field.tag <= unknown[index - 1]!.tag && sorted === unknown) {
      sorted = [...unknown].sort((a: UnknownField, b: UnknownField): number => a.tag - b.tag);
    }
  }
  for (let index: number = 1; index < sorted.length; index++) {
    if (sorted[index]!.tag === sorted[index - 1]!.tag) {
      throw invalidValue('unknown fields with different tag numbers');
    }
  }
  return sorted;
}

/** Gets the JSON text of a message from the JSON of its `fields` and its `unknown` fields. */
export function messageJson(fields: string, unknown: UnknownField[] | undefined, tags: ReadonlySet<number>): string {
  for (const field of unknownFields(unknown, tags)) {
    fields += ',"' + field.tag + '":"' + encodeBase64(field.bytes) + '"';
  }
  return '{' + fields.slice(1) + '}';
}

/**
 * A writer of a message.
 *
 * - The present fields are added in the order of their tags, and then each is written in that order.
 * - The unknown fields are written between them in the order of their tags.
 */
export class MessageWriter {
  /** The writer. */
  private readonly w: Writer;

  /** The unknown fields, in the order of their tags. */
  private readonly unknown: UnknownField[];

  /** The index of the next unknown field to write. */
  private next: number;

  /** The bits of the tags from 1 to 32. */
  private low: number;

  /** The bits of the tags from 33 to 64. */
  private high: number;

  /** The tags above 64. */
  private readonly tags: number[];

  /** The offset of the end list. */
  private ends: number;

  /** The number of fields written. */
  private count: number;

  /** The offset of the start of the message. */
  private start: number;

  /** Creates a new writer of a message with the `unknown` fields, whose fields have the `tags`. */
  constructor(w: Writer, unknown: UnknownField[] | undefined, tags: ReadonlySet<number>) {
    this.w = w;
    this.unknown = unknownFields(unknown, tags);
    this.next = 0;
    this.low = 0;
    this.high = 0;
    this.tags = [];
    this.ends = 0;
    this.count = 0;
    this.start = w.length;
  }

  /** Adds the `tag` of a present field. */
  add(tag: number): void {
    if (tag <= 32) {
      this.low |= 1 << (tag - 1);
    } else if (tag <= 64) {
      this.high |= 1 << (tag - 33);
    } else {
      this.tags.push(tag);
    }
  }

  /** Writes the header, once each present field is added. */
  begin(): void {
    let tags: number[] = this.tags;
    for (const field of this.unknown) {
      if (field.tag > 64) {
        tags = tags === this.tags ? [...tags] : tags;
        tags.push(field.tag);
      } else {
        this.add(field.tag);
      }
    }
    if (tags !== this.tags) {
      tags.sort((a: number, b: number): number => a - b);
    }
    const count: number = bitCount(this.low) + bitCount(this.high) + tags.length;
    if (count === 0) {
      return;
    }
    const w: Writer = this.w;
    const offset: number = w.reserve(10 + 2 * tags.length + 4 * (count - 1));
    const view: DataView = w.view;
    view.setUint16(offset, tags.length, true);
    view.setUint32(offset + 2, this.low, true);
    view.setUint32(offset + 6, this.high, true);
    for (let index: number = 0; index < tags.length; index++) {
      view.setUint16(offset + 10 + 2 * index, tags[index]!, true);
    }
    this.ends = offset + 10 + 2 * tags.length;
  }

  /** Starts the field with the `tag`, after the unknown fields before it. */
  field(tag: number): void {
    this.flush(tag);
    this.end();
  }

  /** Writes the unknown fields after the last field, and checks the length of the message. */
  finish(): void {
    this.flush(0x1_0000);
    this.w.checkLen(this.start);
  }

  /** Writes the unknown fields with a tag before the `tag`. */
  private flush(tag: number): void {
    const unknown: UnknownField[] = this.unknown;
    while (this.next < unknown.length && unknown[this.next]!.tag < tag) {
      this.end();
      this.w.raw(unknown[this.next++]!.bytes);
    }
  }

  /** Sets the end of the field before the next one, when there is one. */
  private end(): void {
    if (this.count > 0) {
      this.w.setEnd(this.ends + 4 * (this.count - 1), this.ends);
    }
    this.count++;
  }
}

/** Counts the bits of the 32-bit `value` that are 1. */
export function bitCount(value: number): number {
  value -= (value >>> 1) & 0x5555_5555;
  value = (value & 0x3333_3333) + ((value >>> 2) & 0x3333_3333);
  return (Math.imul((value + (value >>> 4)) & 0x0f0f_0f0f, 0x0101_0101) >>> 24) & 0xff;
}

/**
 * A reader of the fields of a message, in the order of their tags.
 *
 * - The header is checked when the reader is created, and each field's tag and end when it is reached.
 */
export class MessageReader {
  /** The tag of the field. */
  tag: number;

  /** The offset of the start of the field. */
  start: number;

  /** The offset of the end of the field. */
  end: number;

  /** The reader. */
  private readonly r: Reader;

  /** The offset of the start of the message. */
  private readonly offset: number;

  /** The offset of the end of the message. */
  private readonly limit: number;

  /** The bits of the tags from 1 to 32 that are left. */
  private low: number;

  /** The bits of the tags from 33 to 64 that are left. */
  private high: number;

  /** The number of fields. */
  private readonly count: number;

  /** The number of fields with a tag from 1 to 64. */
  private readonly lowCount: number;

  /** The offset of the end list. */
  private readonly ends: number;

  /** The index of the field. */
  private index: number;

  /** The unknown fields. */
  private unknownFields: UnknownField[] | undefined;

  /** Creates a new reader of the message from the `start` to the `end`, and checks its header. */
  constructor(r: Reader, start: number, end: number) {
    this.r = r;
    this.offset = start;
    this.limit = end;
    this.tag = 0;
    this.start = start;
    this.end = start;
    this.index = 0;
    this.unknownFields = undefined;
    this.low = 0;
    this.high = 0;
    this.count = 0;
    this.lowCount = 0;
    this.ends = start;
    const len: number = end - start;
    if (len === 0) {
      return;
    }
    if (len < 10) {
      throw tooShort(10, len);
    }
    const highCount: number = r.u16(start);
    if (highCount > 0xffff - 64) {
      throw invalid('InvalidMessage');
    }
    this.low = r.u32(start + 2);
    this.high = r.u32(start + 6);
    this.lowCount = bitCount(this.low) + bitCount(this.high);
    this.count = this.lowCount + highCount;
    if (this.count === 0) {
      throw invalid('InvalidMessage');
    }
    this.ends = start + 10 + 2 * highCount;
    this.end = this.ends + 4 * (this.count - 1);
    if (this.end > end) {
      throw tooShort(this.end - start, len);
    }
    if (len > 0xffff_ffff) {
      throw invalid('TooLarge');
    }
  }

  /** Moves to the next field. Returns `false` when there are no more. */
  next(): boolean {
    if (this.index === this.count) {
      return false;
    }
    const r: Reader = this.r;
    let tag: number;
    if (this.low !== 0) {
      tag = trailingZeros(this.low) + 1;
      this.low &= this.low - 1;
    } else if (this.high !== 0) {
      tag = trailingZeros(this.high) + 33;
      this.high &= this.high - 1;
    } else {
      tag = r.u16(this.offset + 10 + 2 * (this.index - this.lowCount));
      if (tag <= Math.max(this.tag, 64)) {
        throw invalid('InvalidMessage');
      }
    }
    const start: number = this.end;
    const end: number = this.index + 1 === this.count ? this.limit : r.end(this.ends, this.index);
    if (end < start || end > this.limit) {
      throw invalid('InvalidEnd');
    }
    this.tag = tag;
    this.start = start;
    this.end = end;
    this.index++;
    return true;
  }

  /** Checks the field has the `size` of a fixed-size value, and gets its start. */
  fixed(size: number): number {
    return this.r.exact(this.start, this.end, size);
  }

  /** Keeps the field as an unknown field. */
  unknown(): void {
    (this.unknownFields ??= []).push({ tag: this.tag, bytes: this.r.bytes.slice(this.start, this.end) });
  }

  /** Gets the `value` of the message with its unknown fields, when it has any. */
  finish<T>(value: T): T {
    if (this.unknownFields !== undefined) {
      (value as { $unknown?: UnknownField[] }).$unknown = this.unknownFields;
    }
    return value;
  }
}

/** Counts the 0 bits of the nonzero 32-bit `value` below its lowest 1 bit. */
function trailingZeros(value: number): number {
  return 31 - Math.clz32(value & -value);
}

/** Creates a variant from its definition, which the generated code gives. */
export function variant<T, R = unknown, B = unknown>(def: VariantDef<NoInfer<T>>): Variant<T, R, B> {
  const members: Member[] = def.cases.map(member);
  const byName: Map<string, number> = new Map(members.map((m: Member): [string, number] => [m.name, m.tag]));
  const tags: ReadonlySet<number> = new Set(members.map((m: Member): number => m.tag));
  class Ref extends VariantRef<T> {
    protected override get $type(): Type<T> {
      return type;
    }

    protected override $case(r: Reader, start: number, end: number): CaseView {
      return def.viewCase(r, start, end);
    }
  }
  class Buf extends VariantBuf<T> {
    protected override get $type(): Type<T> {
      return type;
    }

    protected override $case(r: Reader, start: number, end: number): CaseView {
      return def.viewCase(r, start, end);
    }
  }
  const type: Variant<T, R, B> = {
    ...api<T, R>({
      size: -1,
      kind: 'variant',
      write: def.write,
      read: def.read,
      check: def.check,
      view: (r: Reader, start: number, end: number): R => trusted(Ref.prototype as R, r, start, end),
      toJson: def.toJson,
      readJson: (json: Json, levels: number): T => {
        checkLevels(levels);
        if (typeof json === 'string') {
          const tag: number | undefined = byName.get(json);
          if (tag === undefined) {
            throw invalidJson(`an unknown case ${stringJson(json)}`);
          }
          return def.readCase!(tag, undefined, levels - 1);
        }
        if (!(json instanceof JsonObject)) {
          throw invalidJson(`expected a variant, got ${jsonType(json)}`);
        }
        if (json.keys.length === 0) {
          throw invalidJson('a variant without a case');
        }
        const key: string = json.keys[0]!;
        const value: Json = json.values[0]!;
        let read: T;
        const named: number | undefined = byName.get(key);
        if (named !== undefined) {
          read = def.readCase!(named, value, levels - 1);
        } else {
          const tag: number | undefined = parseTag(key);
          if (tag === undefined) {
            throw invalidJson(`an unknown case ${stringJson(key)}`);
          }
          const bytes: Uint8Array = readBase64(value);
          read = tags.has(tag) ? def.readCase!(tag, bytes, levels - 1) : ({ case: null, tag, bytes } as T);
        }
        if (json.keys.length > 1) {
          throw invalidJson('a variant with more than one case');
        }
        return read;
      },
    }),
    cases: def.cases,
    tags,
    Ref: Ref as unknown as PacketClass<T, R>,
    Buf: Buf as unknown as PacketClass<T, B>,
    writeUnknown: (w: Writer, value: UnknownCase): void => {
      if (!isTag(value.tag) || tags.has(value.tag) || !(value.bytes instanceof Uint8Array)) {
        throw invalidValue('an unknown case with a tag number no case has & its bytes');
      }
      const offset: number = w.reserve(2);
      w.view.setUint16(offset, value.tag, true);
      w.raw(value.bytes);
    },
  };
  return type;
}

/** Checks the tag number of a variant from the `start` to the `end`, and gets it. */
export function variantTag(r: Reader, start: number, end: number): number {
  if (end - start < 2) {
    throw tooShort(2, end - start);
  }
  const tag: number = r.u16(start);
  if (tag === 0) {
    throw invalid('InvalidVariant');
  }
  return tag;
}

/** Keeps the unknown case of a variant with the `tag` from the `start` to the `end`. */
export function unknownCase(r: Reader, tag: number, start: number, end: number): UnknownCase {
  return { case: null, tag, bytes: r.bytes.slice(start, end) };
}

/** Gets the JSON text of an unknown case of a variant. */
export function unknownCaseJson(value: UnknownCase): string {
  return '{"' + value.tag + '":"' + encodeBase64(value.bytes) + '"}';
}

/** Reads the value of a case of a variant with the `codec`, from its JSON or its bytes. */
export function caseValue<T>(codec: Codec<T>, name: string, value: Field, levels: number): T {
  if (value === undefined) {
    throw invalidJson(`an unknown case ${stringJson(name)}`);
  }
  return field(codec, value, levels)!;
}

/** Checks the value of a case of a variant without a value: none, `null` or no bytes. */
export function emptyCase(value: Field): void {
  if (value instanceof Uint8Array) {
    if (value.length > 0) {
      throw tooLong(0, value.length);
    }
  } else if (value !== undefined && value !== null) {
    throw invalidJson(`expected null, got ${jsonType(value)}`);
  }
}

/**
 * Creates an enum of its `cases`, with their schema names, tag numbers and names in the code.
 *
 * - A case has its name in the code only when it is renamed. (ex: `Red:1` or `Dark:2:Deep`)
 * - The JSON has the schema names, and the values the names in the code.
 */
export function enumeration<T extends string | number>(cases: readonly string[]): Enum<T> {
  const parts: string[][] = cases.map((description: string): string[] => description.split(':'));
  const byName: Map<string, number> = new Map(
    parts.map((p: string[]): [string, number] => [p[2] ?? p[0]!, Number(p[1])]),
  );
  const byJson: Map<string, number> = new Map(parts.map((p: string[]): [string, number] => [p[0]!, Number(p[1])]));
  const byTag: Map<number, string> = new Map(
    parts.map((p: string[]): [number, string] => [Number(p[1]), p[2] ?? p[0]!]),
  );
  const jsonByTag: Map<number, string> = new Map(parts.map((p: string[]): [number, string] => [Number(p[1]), p[0]!]));
  const tagOf = (value: T): number => {
    if (typeof value === 'string') {
      const tag: number | undefined = byName.get(value);
      if (tag === undefined) {
        throw invalidValue(`a case name, got ${stringJson(value)}`);
      }
      return tag;
    }
    if (!isTag(value) || byTag.has(value)) {
      throw invalidValue('the name of a case, or a tag number no case has');
    }
    return value;
  };
  const fromTag = (tag: number): T => (byTag.get(tag) ?? tag) as T;
  const fromText = (text: string): T => {
    const tag: number | undefined = byJson.get(text) ?? parseTag(text);
    if (tag === undefined) {
      throw invalidJson(`an unknown case ${stringJson(text)}`);
    }
    return fromTag(tag);
  };
  const text = (value: T): string => {
    const tag: number = tagOf(value);
    return jsonByTag.get(tag) ?? String(tag);
  };
  return {
    ...api<T, T>({
      size: 2,
      kind: 'enum',
      key: { text, parse: fromText },
      write: (w: Writer, value: T): void => {
        const tag: number = tagOf(value);
        const offset: number = w.reserve(2);
        w.view.setUint16(offset, tag, true);
      },
      read: (r: Reader, start: number): T => {
        const tag: number = r.u16(start);
        if (tag === 0) {
          throw invalid('InvalidEnum');
        }
        return fromTag(tag);
      },
      check: (r: Reader, start: number): void => {
        if (r.u16(start) === 0) {
          throw invalid('InvalidEnum');
        }
      },
      view: (r: Reader, start: number): T => fromTag(r.u16(start)),
      compare: (a: T, b: T): number => tagOf(a) - tagOf(b),
      toJson: (value: T): string => {
        const tag: number = tagOf(value);
        const name: string | undefined = jsonByTag.get(tag);
        return name === undefined ? String(tag) : '"' + name + '"';
      },
      readJson: (json: Json): T => {
        if (typeof json === 'string') {
          return fromText(json);
        }
        if (json instanceof JsonNumber && /^[1-9][0-9]*$/.test(json.text) && Number(json.text) <= 0xffff) {
          return fromTag(Number(json.text));
        }
        throw invalidJson(`expected the name or the tag number of a case, got ${jsonType(json)}`);
      },
    }),
    cases,
    tag: tagOf,
    fromTag,
  };
}
