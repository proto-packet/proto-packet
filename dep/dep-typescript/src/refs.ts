/**
 * The refs and bufs of encoded values: the base classes of the generated ones, and the forms of variants.
 *
 * - A ref reads the fields of a value from its bytes, when each is got.
 * - Its bytes are checked when it is made, exactly as they are decoded, so its getters don't fail.
 * - A buf owns its bytes, and its setters write them: in place when the size doesn't change, and else anew.
 * - A mut is a ref of the program's bytes, whose setters write its fixed-size fields in place.
 * - A buf sets an element of a list, an array, a set or a map by writing the field anew, with an edit.
 * - The bytes of a ref and of a mut are the program's, which must not change while it is used.
 *
 * @module
 */

import type { Build } from './build.ts';
import type { Codec } from './codec.ts';
import { ArrayCodec } from './collections.ts';
import type { Edit } from './edit.ts';
import { invalid, invalidValue } from './error.ts';
import { MAX_LEVELS, Reader } from './reader.ts';
import { bytes as scalarBytes } from './scalars.ts';
import {
  bitCount,
  encode,
  type Message,
  MessageReader,
  MessageWriter,
  type Type,
  type UnknownCase,
  type UnknownField,
} from './types.ts';
import { bit, Writer } from './writer.ts';

/** The most bytes of a variable-size value, and the largest end. */
const MAX_LEN: number = 0xffff_ffff;

/** A class of refs `R`, of values of the type `T`: a ref, a mut or a buf. */
export interface PacketClass<T, R> {
  /** Creates a new ref of the `bytes`, which are checked to be the only encoding of a value. */
  new (bytes: Uint8Array): R;

  /** The prototype of the refs. */
  readonly prototype: R;

  /** Creates a new ref of a copy of the encoding of the `value`: a native value, a builder or a ref. */
  from(value: Build<T> | PacketRef<T>): R;
}

/** The value type of the ref `R`. */
type ValueOf<R> = R extends PacketRef<infer T> ? T : never;

/** A value of the type `T` that a setter takes, of the type of its codec: a native value or a builder. */
type Built<T> = NoInfer<T | Build<T>>;

/** The internals of a ref, which only the runtime sets. */
interface Internals {
  $r: Reader;
  $start: number;
  $end: number;
  $open(): void;
}

/** Creates a new ref of the `prototype` of the bytes from the `start` to the `end`, which are checked. */
export function trusted<R>(prototype: R, r: Reader, start: number, end: number): R {
  const ref: Internals = Object.create(prototype as object) as Internals;
  ref.$r = r;
  ref.$start = start;
  ref.$end = end;
  ref.$open();
  return ref as R;
}

/** Checks the `bytes` are the only encoding of a value of the `type`, and gets their reader. */
function checked(type: Codec<unknown>, bytes: Uint8Array): Reader {
  if (!(bytes instanceof Uint8Array)) {
    throw invalidValue('a Uint8Array');
  }
  const r: Reader = new Reader(bytes);
  if (type.size >= 0) {
    r.exact(0, bytes.length, type.size);
  }
  type.check(r, 0, bytes.length, MAX_LEVELS);
  return r;
}

/**
 * Checks the `bytes` are bytes, and gets a copy of them, which a buf owns.
 *
 * - A Node `Buffer` is copied too, whose `slice` doesn't copy.
 */
export function copy(bytes: Uint8Array): Uint8Array {
  if (!(bytes instanceof Uint8Array)) {
    throw invalidValue('a Uint8Array');
  }
  return new Uint8Array(bytes);
}

/** Writes the `value` of the `codec` as a field of a value at the top level. */
function written<T>(codec: Codec<T>, value: Built<T>, capacity: number): Writer {
  const w: Writer = new Writer(capacity);
  codec.write(w, value as T, MAX_LEVELS - 1);
  return w;
}

/**
 * A ref of an encoded value of the type `T`: a struct, a message or a variant.
 *
 * - The members of the runtime start with `$`, which no field name does.
 */
export abstract class PacketRef<T> {
  /** The reader of the bytes. */
  protected $r: Reader;

  /** The offset of the start of the value. */
  protected $start: number;

  /** The offset of the end of the value. */
  protected $end: number;

  /** Creates a new ref of the `bytes`, which are checked to be the only encoding of a value. */
  constructor(bytes: Uint8Array) {
    const self: PacketRef<T> = this;
    this.$r = checked(self.$type, bytes);
    this.$start = 0;
    this.$end = bytes.length;
    this.$open();
  }

  /** Creates a new ref of a copy of the encoding of the `value`: a native value, a builder or a ref. */
  static from<R extends PacketRef<unknown>>(
    this: { readonly prototype: R },
    value: Build<ValueOf<R>> | PacketRef<ValueOf<R>>,
  ): R {
    const type: Type<unknown> = this.prototype.$type;
    let bytes: Uint8Array;
    if (value instanceof PacketRef) {
      if (value.$type !== type) {
        throw invalidValue('a ref of the same type');
      }
      bytes = value.$encode();
    } else {
      bytes = encode(type, value);
    }
    return trusted(this.prototype, new Reader(bytes), 0, bytes.length);
  }

  /** The type of the value. */
  protected abstract get $type(): Type<T>;

  /** Opens the ref once its bytes are set, for a ref that reads something first. */
  protected $open(): void {}

  /** The encoded bytes, which are a view of the bytes the ref was made from. */
  get $bytes(): Uint8Array {
    return this.$r.bytes.subarray(this.$start, this.$end);
  }

  /** Decodes the value. */
  $decode(): T {
    return this.$type.read(this.$r, this.$start, this.$end, MAX_LEVELS);
  }

  /** Gets a copy of the encoded bytes. */
  $encode(): Uint8Array {
    return this.$r.bytes.slice(this.$start, this.$end);
  }

  /** Replaces the bytes with the new `bytes`, of the same value but for a field that was set. */
  protected $replace(bytes: Uint8Array): void {
    this.$r = new Reader(bytes);
    this.$start = 0;
    this.$end = bytes.length;
  }

  /** Writes the fixed-size `value` of the `codec` in place at the `offset`. */
  protected $setBytes<V>(offset: number, codec: Codec<V>, value: Built<V>): void {
    const w: Writer = written(codec, value, codec.size);
    this.$r.bytes.set(w.bytes.subarray(0, codec.size), this.$start + offset);
  }

  /** Sets the bit at the `index` of the byte at the `offset` to the bit of the `value`. */
  protected $setBit(offset: number, index: number, value: boolean): void {
    this.$writeBit(this.$r.bytes, this.$start + offset, index, value);
  }

  /**
   * Writes the optional fixed-size `value` of the `codec` in place at the `offset`, or zeros when it is absent.
   *
   * - Its presence is the bit at the `index` of the byte at the `presence` offset, unless the offset is -1.
   */
  protected $setOption<V>(
    offset: number,
    codec: Codec<V>,
    value: Built<V> | undefined,
    presence: number,
    index: number,
  ): void {
    if (value === undefined) {
      this.$r.bytes.fill(0, this.$start + offset, this.$start + offset + codec.size);
    } else {
      this.$setBytes(offset, codec, value);
    }
    if (presence >= 0) {
      this.$writeBit(this.$r.bytes, this.$start + presence, index, value !== undefined);
    }
  }

  /**
   * Sets the bit at the `index` of the byte at the `offset` to the optional `value`, which is 0 when it is absent.
   *
   * - Its presence is the bit at the `presenceIndex` of the byte at the `presence` offset.
   */
  protected $setOptionBit(
    offset: number,
    index: number,
    value: boolean | undefined,
    presence: number,
    presenceIndex: number,
  ): void {
    this.$setBit(offset, index, value === undefined ? false : value);
    this.$writeBit(this.$r.bytes, this.$start + presence, presenceIndex, value !== undefined);
  }

  /**
   * Writes the `value` of the `codec` as the entry at the `index` of the tail of a struct, and the bytes anew.
   *
   * - The end list is at the `ends` offset, and has the `count` of ends.
   * - An optional value has its `presence`: the offset of its presence bit, or -1 when it has none.
   * - The presence bit is at the `presenceIndex` of its byte.
   * - An absent value is an empty entry.
   */
  protected $setTail<V>(
    ends: number,
    count: number,
    index: number,
    codec: Codec<V>,
    value: Built<V> | undefined,
    presence?: number,
    presenceIndex?: number,
  ): void {
    const r: Reader = this.$r;
    const start: number = this.$start;
    const endsAt: number = start + ends;
    const from: number = index === 0 ? endsAt + 4 * count : r.end(endsAt, index - 1);
    const to: number = index === count ? this.$end : r.end(endsAt, index);
    const w: Writer = new Writer(this.$end - start + 16);
    w.raw(r.bytes.subarray(start, from));
    if (presence === undefined || value !== undefined) {
      codec.write(w, value as V, MAX_LEVELS - 1);
    }
    const delta: number = w.length - (from - start) - (to - from);
    w.raw(r.bytes.subarray(to, this.$end));
    for (let at: number = index; at < count; at++) {
      const end: number = w.view.getUint32(ends + 4 * at, true) + delta;
      if (end > MAX_LEN) {
        throw invalid('TooLarge');
      }
      w.view.setUint32(ends + 4 * at, end, true);
    }
    w.checkLen(0);
    if (presence !== undefined && presence >= 0) {
      this.$writeBit(w.bytes, presence, presenceIndex!, value !== undefined);
    }
    this.$replace(w.finish());
  }

  /**
   * Sets the element at the `index` of the fixed-size array of the `codec` at the `offset`, in place.
   *
   * - An optional array has its presence: the offset of its presence bit, and the `presenceIndex` of the bit.
   * - An `index` past the last element fails with `IndexOutOfRange`, and so does any `index` of an absent array.
   */
  protected $setElement<V>(
    offset: number,
    codec: Codec<V[]>,
    index: number,
    value: Built<V>,
    presence?: number,
    presenceIndex?: number,
  ): void {
    if (!(codec instanceof ArrayCodec)) {
      throw invalidValue('the codec of an array');
    }
    const absent: boolean = presence !== undefined && !this.$r.bit(this.$start + presence, presenceIndex!);
    if (absent || !(Number.isInteger(index) && index >= 0 && index < codec.len)) {
      throw invalid('IndexOutOfRange');
    }
    const element: Codec<V> = (codec as ArrayCodec<V, unknown>).element;
    if (element.kind === 'bool') {
      this.$setBit(offset + (index >> 3), index & 7, value as boolean);
    } else {
      this.$setBytes(offset + index * element.size, element, value);
    }
  }

  /**
   * Changes the entry at the `index` of the tail of a struct with the `edit`, and the bytes anew, and gets if it
   * changed.
   *
   * - The end list is at the `ends` offset, and has the `count` of ends.
   * - An optional field has its presence: the offset of its presence bit, and the `presenceIndex` of the bit.
   * - An absent field is `undefined` to the `edit`, and a field it changes is present.
   */
  protected $editTail(
    ends: number,
    count: number,
    index: number,
    edit: Edit,
    presence?: number,
    presenceIndex?: number,
  ): boolean {
    const r: Reader = this.$r;
    const endsAt: number = this.$start + ends;
    let bytes: Uint8Array | undefined = undefined;
    if (presence === undefined || r.bit(this.$start + presence, presenceIndex!)) {
      const from: number = index === 0 ? endsAt + 4 * count : r.end(endsAt, index - 1);
      bytes = r.bytes.subarray(from, index === count ? this.$end : r.end(endsAt, index));
    }
    const edited: Uint8Array | undefined = edit(bytes);
    if (edited === undefined) {
      return false;
    }
    this.$setTail(ends, count, index, scalarBytes, edited, presence, presenceIndex);
    return true;
  }

  /** Sets the `bit` of the byte of the `bytes` at the `offset` to the bit of the `value`. */
  private $writeBit(bytes: Uint8Array, offset: number, index: number, value: boolean): void {
    bytes[offset] = (bytes[offset]! & ~(1 << index)) | (bit(value) << index);
  }
}

/**
 * A ref of an encoded message, whose fields are found by their tags in its header.
 *
 * - A field is found by the bits of the tags from 1 to 64, and by a binary search of the tags above.
 */
export abstract class MessageRef<T> extends PacketRef<T> {
  protected abstract override get $type(): Message<T>;

  /**
   * The fields that the type doesn't know, with their bytes, or `undefined` when there are none.
   *
   * - The bytes are a view of the bytes of the message.
   */
  get $unknown(): UnknownField[] | undefined {
    const tags: ReadonlySet<number> = this.$type.tags;
    const r: Reader = this.$r;
    const m: MessageReader = new MessageReader(r, this.$start, this.$end);
    let unknown: UnknownField[] | undefined = undefined;
    while (m.next()) {
      if (!tags.has(m.tag)) {
        (unknown ??= []).push({ tag: m.tag, bytes: r.bytes.subarray(m.start, m.end) });
      }
    }
    return unknown;
  }

  /** Gets the view of the field with the `tag` and the `codec`, or `undefined` when it is absent. */
  protected $get<V>(tag: number, codec: Codec<unknown, V>): V | undefined {
    const index: number = this.$find(tag);
    if (index < 0) {
      return undefined;
    }
    const r: Reader = this.$r;
    const start: number = this.$start;
    const highCount: number = r.u16(start);
    const count: number = bitCount(r.u32(start + 2)) + bitCount(r.u32(start + 6)) + highCount;
    const ends: number = start + 10 + 2 * highCount;
    const from: number = index === 0 ? ends + 4 * (count - 1) : r.end(ends, index - 1);
    return codec.view(r, from, index + 1 === count ? this.$end : r.end(ends, index));
  }

  /**
   * Sets the field with the `tag` to the `value` of the `codec`, or removes it when it is `undefined`.
   *
   * - A fixed-size value of a present field is written in place, and else the bytes are written anew.
   */
  protected $set<V>(tag: number, codec: Codec<V>, value: Built<V> | undefined): void {
    const index: number = this.$find(tag);
    if (value !== undefined && index >= 0 && codec.size >= 0) {
      const r: Reader = this.$r;
      const start: number = this.$start;
      const highCount: number = r.u16(start);
      const count: number = bitCount(r.u32(start + 2)) + bitCount(r.u32(start + 6)) + highCount;
      const ends: number = start + 10 + 2 * highCount;
      const w: Writer = written(codec, value, codec.size);
      r.bytes.set(w.bytes.subarray(0, codec.size), index === 0 ? ends + 4 * (count - 1) : r.end(ends, index - 1));
      return;
    }
    if (value === undefined && index < 0) {
      return;
    }
    const r: Reader = this.$r;
    const others: UnknownField[] = [];
    const m: MessageReader = new MessageReader(r, this.$start, this.$end);
    while (m.next()) {
      if (m.tag !== tag) {
        others.push({ tag: m.tag, bytes: r.bytes.subarray(m.start, m.end) });
      }
    }
    const w: Writer = new Writer(this.$end - this.$start + 16);
    const mw: MessageWriter = new MessageWriter(w, others, new Set([tag]));
    if (value !== undefined) {
      mw.add(tag);
    }
    mw.begin();
    if (value !== undefined) {
      mw.field(tag);
      codec.write(w, value as V, MAX_LEVELS - 1);
    }
    mw.finish();
    this.$replace(w.finish());
  }

  /**
   * Changes the field with the `tag` with the `edit`, and the bytes anew, and gets if it changed.
   *
   * - An absent field is `undefined` to the `edit`, and a field it changes is present.
   */
  protected $edit(tag: number, edit: Edit): boolean {
    const edited: Uint8Array | undefined = edit(this.$get(tag, scalarBytes));
    if (edited === undefined) {
      return false;
    }
    this.$set(tag, scalarBytes, edited);
    return true;
  }

  /** Gets the index of the field with the `tag`, or -1 when it is absent. */
  private $find(tag: number): number {
    const r: Reader = this.$r;
    const start: number = this.$start;
    if (start === this.$end) {
      return -1;
    }
    const low: number = r.u32(start + 2);
    const high: number = r.u32(start + 6);
    if (tag <= 32) {
      return (low >>> (tag - 1)) & 1 ? bitCount(low & ~(-1 << (tag - 1))) : -1;
    }
    if (tag <= 64) {
      return (high >>> (tag - 33)) & 1 ? bitCount(low) + bitCount(high & ~(-1 << (tag - 33))) : -1;
    }
    let first: number = 0;
    let last: number = r.u16(start);
    while (first < last) {
      const mid: number = (first + last) >>> 1;
      const at: number = r.u16(start + 10 + 2 * mid);
      if (at === tag) {
        return bitCount(low) + bitCount(high) + mid;
      }
      if (at < tag) {
        first = mid + 1;
      } else {
        last = mid;
      }
    }
    return -1;
  }
}

/** The view of a case of a variant, which its ref has: its name and the ref of its value, or the unknown case. */
export type CaseView = { readonly case: string; readonly value?: unknown } | UnknownCase;

/** Gets the view of the unknown case of a variant from the `start` to the `end`, with its bytes. */
export function unknownCaseView(r: Reader, start: number, end: number): UnknownCase {
  return { case: null, tag: r.u16(start), bytes: r.bytes.subarray(start + 2, end) };
}

/**
 * A ref of an encoded variant, which has the case and the ref of the value.
 *
 * - Its case and value are read when it is made, so a ref is narrowed by its case like a native value.
 */
export abstract class VariantRef<T> extends PacketRef<T> {
  /** The name of the case in the code, or `null` when the case is unknown. */
  declare readonly case: string | null;

  /** The ref of the value, when the case has one. */
  declare readonly value?: unknown;

  /** The tag number of an unknown case. */
  declare readonly tag?: number;

  /** The bytes of the value of an unknown case. */
  declare readonly bytes?: Uint8Array;

  /** Gets the view of the case from the `start` to the `end`. */
  protected abstract $case(r: Reader, start: number, end: number): CaseView;

  protected override $open(): void {
    const self: Record<string, unknown> = this as unknown as Record<string, unknown>;
    delete self['value'];
    delete self['tag'];
    delete self['bytes'];
    Object.assign(this, this.$case(this.$r, this.$start, this.$end));
  }
}

/** A buf of an encoded variant, which owns its bytes and is set to a value. */
export abstract class VariantBuf<T> extends VariantRef<T> {
  /** Creates a new buf of a copy of the `bytes`, which are checked to be the only encoding of a value. */
  constructor(bytes: Uint8Array) {
    super(copy(bytes));
  }

  /** Sets the value, which is a native value or a builder. */
  $set(value: Build<T>): void {
    this.$replace(encode(this.$type, value as T));
    this.$open();
  }
}
