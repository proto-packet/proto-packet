/**
 * Checks each function that changes a buf or a mut, with the fields of another encoding.
 *
 * - The input is a type, the length of the first encoding, an index, the first encoding, then the second.
 * - A form starts as the first encoding, and its fields are changed to the ones of the second.
 * - A change leaves the encoding of the native value with the same change, which every getter reads.
 * - A change that is undone or that fails leaves the bytes as they were.
 *
 * @module
 */

import assert from 'node:assert/strict';
import { PacketError, type PacketRef, VariantBuf } from 'proto-packet';
import {
  builderOf,
  call,
  checkForm,
  hex,
  keyOf,
  propertiesOf,
  type Setter,
  settersOf,
  throwsReason,
} from '../../test-typescript/tests/support.ts';
import { type Forms, type RefClass, TYPES } from './support.ts';

/** The fields of a native struct or message, by their names. */
type Fields = Record<string, unknown>;

/** A buf or a mut, beside the native value that gets the same changes. */
class Changed {
  /** The native value. */
  readonly native: Fields;

  /** The buf or the mut. */
  readonly form: PacketRef<unknown>;

  /** The forms of the type. */
  private readonly forms: Forms;

  /** The hex of the encoding it starts as. */
  private readonly first: string;

  /** Creates a new form of the `formClass` of a copy of the `first` bytes. */
  constructor(forms: Forms, formClass: RefClass, first: Uint8Array) {
    this.native = forms.type.decode(first) as Fields;
    this.form = new formClass(Uint8Array.from(first));
    this.forms = forms;
    this.first = hex(first);
  }

  /** Checks that the form is the encoding of the native value, and reads as it. */
  check(): void {
    // the decoded value has its keys in order, which the native value may not after a change
    const encoded: Uint8Array = this.forms.type.encode(this.native);
    checkForm(this.forms.type, this.forms.type.decode(encoded), this.form, hex(encoded));
  }

  /** Checks that the form has the bytes it started as. */
  checkUndone(setter: string): void {
    assert.equal(hex(this.form.$bytes), this.first, `${this.forms.name}.${setter}`);
  }
}

/** Checks the setter of the field with the `name`, with the value of each native value. */
function checkField(changed: Changed, name: string, from: Fields, to: Fields): void {
  for (const [value, given] of [
    [to[name], builderOf(to[name])],
    [from[name], from[name]],
  ]) {
    changed.native[name] = value;
    (changed.form as unknown as Fields)[name] = given;
    changed.check();
  }
  changed.checkUndone(name);
}

/** Checks the setter of an element of a list or an array, which has no element past the last one. */
function checkElement(changed: Changed, [method, , field]: Setter, to: Fields, index: number): void {
  const values: ArrayLike<unknown> = (to[field] as ArrayLike<unknown> | undefined) ?? [];
  if (values.length === 0) {
    return;
  }
  const value: unknown = values[index % values.length];
  const elements: unknown[] = (changed.native[field] as unknown[] | undefined) ?? [];
  if (index < elements.length) {
    const old: unknown = elements[index];
    for (const [element, given] of [
      [value, builderOf(value)],
      [old, old],
    ]) {
      elements[index] = element;
      call(changed.form, method, index, given);
      changed.check();
    }
  } else {
    throwsReason(() => call(changed.form, method, index, value), 'IndexOutOfRange');
  }
  changed.checkUndone(method);
}

/** Checks the setter of an entry of a map, and the function that removes it. */
function checkEntry(changed: Changed, [method, , field]: Setter, to: Fields, index: number): void {
  const entries: [unknown, unknown][] = [...((to[field] as Map<unknown, unknown> | undefined) ?? [])];
  if (entries.length === 0) {
    return;
  }
  const [key, value]: [unknown, unknown] = entries[index % entries.length]!;
  const isAbsent: boolean = changed.native[field] === undefined;
  const map: Map<unknown, unknown> = (changed.native[field] ??= new Map()) as Map<unknown, unknown>;
  const oldKey: unknown = keyOf(map, key);
  const old: unknown = map.get(oldKey);
  map.set(oldKey ?? key, value);
  call(changed.form, method, key, builderOf(value));
  changed.check();
  map.delete(oldKey ?? key);
  checkRemoved(changed, method.replace(/^set/, 'remove'), key);
  if (oldKey !== undefined) {
    map.set(oldKey, old);
    call(changed.form, method, key, old);
    changed.check();
  }
  // an entry that is removed from a map that was absent leaves an empty map
  if (!isAbsent) {
    changed.checkUndone(method);
  }
}

/** Checks the function that adds an element to a set, and the one that removes it. */
function checkMember(changed: Changed, [method, , field]: Setter, to: Fields, index: number): void {
  const members: unknown[] = [...((to[field] as Set<unknown> | undefined) ?? [])];
  if (members.length === 0) {
    return;
  }
  const member: unknown = members[index % members.length];
  const isAbsent: boolean = changed.native[field] === undefined;
  const set: Set<unknown> = (changed.native[field] ??= new Set()) as Set<unknown>;
  const old: unknown = keyOf(set, member);
  set.add(old ?? member);
  assert.equal(call(changed.form, method, member), old === undefined, method);
  changed.check();
  set.delete(old ?? member);
  checkRemoved(changed, method.replace(/^add/, 'remove'), member);
  if (old !== undefined) {
    set.add(old);
    assert.equal(call(changed.form, method, member), true, method);
    changed.check();
  }
  // an element that is removed from a set that was absent leaves an empty set
  if (!isAbsent) {
    changed.checkUndone(method);
  }
}

/** Checks that the `method` removes the `key` that the native value no longer has, and then finds none. */
function checkRemoved(changed: Changed, method: string, key: unknown): void {
  for (const isRemoved of [true, false]) {
    assert.equal(call(changed.form, method, key), isRemoved, method);
    changed.check();
  }
}

/** Checks the setters of a buf or a mut of the `formClass`, each from the `first` bytes. */
function checkSetters(
  forms: Forms,
  formClass: RefClass,
  first: Uint8Array,
  from: Fields,
  to: Fields,
  index: number,
): void {
  for (const name of propertiesOf(formClass.prototype as object, 'set')) {
    checkField(new Changed(forms, formClass, first), name, from, to);
  }
  for (const setter of settersOf(formClass.prototype as object)) {
    const changed: Changed = new Changed(forms, formClass, first);
    switch (setter[1]) {
      case 'at':
        checkElement(changed, setter, to, index);
        break;
      case 'entry':
        checkEntry(changed, setter, to, index);
        break;
      case 'add':
        checkMember(changed, setter, to, index);
        break;
      // a function that removes is checked with the one that adds
      case 'remove':
      case 'removeEntry':
        break;
    }
  }
}

/** Checks the setter of a buf of a variant, with each of the values. */
function checkCases(forms: Forms, first: Uint8Array, second: Uint8Array, from: unknown, to: unknown): void {
  const buf: PacketRef<unknown> = new forms.buf(first);
  for (const [value, given, expected] of [
    [to, builderOf(to), second],
    [from, from, first],
  ] as [unknown, unknown, Uint8Array][]) {
    call(buf, '$set', given);
    checkForm(forms.type, value, buf, hex(expected));
  }
}

/** Decodes the `bytes` as a value of the type of the `forms`, or gets `undefined` when they aren't valid. */
function decoded(forms: Forms, bytes: Uint8Array): unknown {
  try {
    return forms.type.decode(bytes);
  } catch (error: unknown) {
    assert.ok(error instanceof PacketError, `${forms.name}: ${String(error)}`);
    return undefined;
  }
}

/** Checks the `data` as two encodings of a type, whose first two bytes are the index of the type in `TYPES`. */
export function fuzz(data: Uint8Array): void {
  if (data.length < 4) {
    return;
  }
  const forms: Forms = TYPES[(data[0]! | (data[1]! << 8)) % TYPES.length]!;
  const end: number = 4 + data[2]!;
  const first: Uint8Array = data.subarray(4, end);
  const second: Uint8Array = data.subarray(end);
  const from: unknown = decoded(forms, first);
  const to: unknown = decoded(forms, second);
  if (from === undefined || to === undefined) {
    return;
  }
  if (forms.buf.prototype instanceof VariantBuf) {
    checkCases(forms, first, second, from, to);
    return;
  }
  for (const formClass of forms.mut === undefined ? [forms.buf] : [forms.buf, forms.mut]) {
    checkSetters(forms, formClass, first, from as Fields, to as Fields, data[3]!);
  }
}
