import assert from 'node:assert/strict';
import { test } from 'node:test';
import { isDeepStrictEqual } from 'node:util';
import { MAX_LEVELS, PacketRef } from 'proto-packet';
import { Collections, CollectionsBuf } from '../src/messages/collections.js';
import { ArrayFields, ArrayFieldsBuf, ArrayFieldsMut } from '../src/structs/arrays.js';
import { Tree, TreeBuf } from '../src/structs/lists.js';
import { MapFields, MapFieldsBuf } from '../src/structs/maps.js';
import { Point, PointBuf, PointMut } from '../src/structs/nested.js';
import { SetFields, SetFieldsBuf } from '../src/structs/sets.js';
import { builderOf, bytes, formsOf, hex, readVectors, throwsReason } from './support.js';

/**
 * The kind of an element setter: of a list or an array, of a map, or of a set.
 *
 * @typedef {'at' | 'entry' | 'removeEntry' | 'add' | 'remove'} Kind
 */

/**
 * An element setter of a form: its name, its kind and the name of its field.
 *
 * @typedef {[string, Kind, string]} Setter
 */

/** @type {[RegExp, Kind][]} */
const KINDS = [
  [/^set(.+)At$/, 'at'],
  [/^set(.+)Entry$/, 'entry'],
  [/^remove(.+)Entry$/, 'removeEntry'],
  [/^add(.+)Element$/, 'add'],
  [/^remove(.+)Element$/, 'remove'],
];

/**
 * Gets the element setters of the `prototype` and the prototypes above it.
 *
 * @param {object} prototype
 * @returns {Setter[]}
 */
function settersOf(prototype) {
  /** @type {Setter[]} */
  const setters = [];
  for (let at = prototype; at !== null && at !== PacketRef.prototype; at = Object.getPrototypeOf(at)) {
    for (const [name, descriptor] of Object.entries(Object.getOwnPropertyDescriptors(at))) {
      const kind = KINDS.find(([pattern]) => pattern.test(name));
      if (typeof descriptor.value === 'function' && kind !== undefined) {
        const field = /** @type {string} */ (kind[0].exec(name)?.[1]);
        setters.push([name, kind[1], field.charAt(0).toLowerCase() + field.slice(1)]);
      }
    }
  }
  return setters;
}

/**
 * Calls the `method` of the `target` with the `args`, and gets its result.
 *
 * @param {unknown} target
 * @param {string} method
 * @param {...unknown} args
 * @returns {unknown}
 */
function call(target, method, ...args) {
  const methods = /** @type {Record<string, (...args: unknown[]) => unknown>} */ (target);
  return /** @type {(...args: unknown[]) => unknown} */ (methods[method]).apply(target, args);
}

/**
 * Gets the key of the `collection` that is deeply equal to the `key`, or `undefined` when it has none.
 *
 * @param {Set<unknown> | Map<unknown, unknown>} collection
 * @param {unknown} key
 * @returns {unknown}
 */
function keyOf(collection, key) {
  return [...collection.keys()].find((other) => isDeepStrictEqual(other, key));
}

/**
 * Gets the encodings of the vectors, by the schema names of their types.
 *
 * @returns {Map<string, Uint8Array[]>}
 */
function encodingsByType() {
  /** @type {Map<string, Uint8Array[]>} */
  const encodings = new Map();
  for (const vector of readVectors()) {
    const list = encodings.get(vector.type) ?? [];
    list.push(bytes(vector.hex));
    encodings.set(vector.type, list);
  }
  return encodings;
}

/**
 * Sets each element of the field of the `native` value and of its `form` with the `setter`, to an element of `other`.
 *
 * - The form is checked to be the encoding of the native value after each element, by the `encoded` bytes.
 * - An element past the last one, and any element of an absent field, fails and changes nothing.
 *
 * @param {import('proto-packet').Type<unknown>} type
 * @param {Record<string, unknown>} native
 * @param {PacketRef<unknown>} form
 * @param {() => Uint8Array} encoded
 * @param {Setter} setter
 * @param {Record<string, unknown>} other
 */
function setEach(type, native, form, encoded, [method, , field], other) {
  const values = /** @type {unknown[] | undefined} */ (other[field]) ?? [];
  if (values.length === 0) {
    return;
  }
  const elements = /** @type {unknown[] | undefined} */ (native[field]) ?? [];
  for (let index = 0; index < elements.length; index++) {
    const value = values[index % values.length];
    elements[index] = value;
    call(form, method, index, index % 2 === 0 ? value : builderOf(value));
    assert.equal(hex(encoded()), hex(type.encode(native)), `${method}(${index})`);
  }
  for (const index of [elements.length, -1, 0.5]) {
    throwsReason(() => call(form, method, index, values[0]), 'IndexOutOfRange');
  }
  assert.equal(hex(encoded()), hex(type.encode(native)), method);
}

/**
 * Edits the map or the set field of the `native` value and of its `buf` with the `setter`, with the elements of
 * `other`.
 *
 * - An entry setter and an element adder add the entries or the elements of `other`.
 * - A remover removes each entry or element of the field, and then one that isn't there.
 *
 * @param {import('proto-packet').Type<unknown>} type
 * @param {Record<string, unknown>} native
 * @param {PacketRef<unknown>} buf
 * @param {Setter} setter
 * @param {Record<string, unknown>} other
 */
function editEach(type, native, buf, [method, kind, field], other) {
  /** @type {(message: string) => void} */
  const check = (message) => assert.equal(hex(buf.$bytes), hex(type.encode(native)), message);
  const theirs = /** @type {Set<unknown> | Map<unknown, unknown> | undefined} */ (other[field]);
  if (kind === 'entry' || kind === 'add') {
    for (const element of theirs ?? []) {
      const ours = /** @type {Set<unknown> | Map<unknown, unknown>} */ (
        native[field] ??= kind === 'add' ? new Set() : new Map()
      );
      if (ours instanceof Map) {
        const [key, value] = /** @type {[unknown, unknown]} */ (element);
        ours.set(keyOf(ours, key) ?? key, value);
        assert.equal(call(buf, method, key, builderOf(value)), undefined);
      } else {
        const isNew = keyOf(ours, element) === undefined;
        ours.add(keyOf(ours, element) ?? element);
        assert.equal(call(buf, method, element), isNew);
      }
      check(method);
    }
    return;
  }
  const ours = /** @type {Set<unknown> | Map<unknown, unknown> | undefined} */ (native[field]);
  for (const key of [...(ours?.keys() ?? [])]) {
    ours?.delete(key);
    assert.equal(call(buf, method, key), true, method);
    check(method);
    assert.equal(call(buf, method, key), false, method);
  }
  for (const key of theirs?.keys() ?? []) {
    if (ours === undefined || keyOf(ours, key) === undefined) {
      assert.equal(call(buf, method, key), false, method);
    }
  }
  check(method);
}

test('a buf sets each element of a field to an element of another vector of its type', async (t) => {
  let count = 0;
  for (const [name, encodings] of encodingsByType()) {
    const forms = await formsOf(name);
    if (forms === undefined) {
      continue;
    }
    for (const setter of settersOf(forms.buf.prototype)) {
      for (const from of encodings) {
        for (const to of encodings) {
          count++;
          const native = /** @type {Record<string, unknown>} */ (forms.type.decode(from));
          const other = /** @type {Record<string, unknown>} */ (forms.type.decode(to));
          const buf = new forms.buf(from);
          if (setter[1] === 'at') {
            setEach(forms.type, native, buf, () => buf.$bytes, setter, other);
          } else {
            editEach(forms.type, native, buf, setter, other);
          }
          assert.ok(new forms.buf(buf.$bytes), `${name}.${setter[0]}`);
        }
      }
    }
  }
  assert.ok(count > 0);
  t.diagnostic(`${count} edits`);
});

test("a mut sets each element of a fixed-size array in the caller's bytes", async (t) => {
  let count = 0;
  for (const [name, encodings] of encodingsByType()) {
    const forms = await formsOf(name);
    if (forms?.mut === undefined) {
      continue;
    }
    for (const setter of settersOf(forms.mut.prototype)) {
      assert.equal(setter[1], 'at', `${name}.${setter[0]}`);
      for (const from of encodings) {
        for (const to of encodings) {
          count++;
          const native = /** @type {Record<string, unknown>} */ (forms.type.decode(from));
          const other = /** @type {Record<string, unknown>} */ (forms.type.decode(to));
          const caller = from.slice();
          setEach(forms.type, native, new forms.mut(caller), () => caller, setter, other);
        }
      }
    }
  }
  assert.ok(count > 0);
  t.diagnostic(`${count} edits`);
});

/**
 * Gets the `ArrayFields` the tests set the elements of.
 *
 * @returns {import('../src/structs/arrays.js').ArrayFields}
 */
function arrays() {
  return {
    one: [1, 2, 3],
    two: [true, false],
    three: [
      { x: 1, y: 2 },
      { x: 3, y: 4 },
    ],
    four: [Uint8Array.of(1, 2, 3), Uint8Array.of(4, 5, 6)],
    six: [
      [1, 2],
      [3, 4],
    ],
    seven: ['a', 'bc'],
  };
}

test('an element of an array in the header is set in place, & of the tail by writing the field again', () => {
  const expected = arrays();
  expected.one[1] = 9;
  expected.three[0] = { x: 7, y: 7 };
  const caller = ArrayFields.encode(arrays());
  const buf = ArrayFieldsBuf.from(arrays());
  for (const encoded of [new ArrayFieldsMut(caller), buf]) {
    encoded.setOneAt(1, 9);
    encoded.setThreeAt(0, { x: 7, y: 7 });
    throwsReason(() => encoded.setOneAt(3, 0), 'IndexOutOfRange');
    throwsReason(() => encoded.setFiveAt(0, 1), 'IndexOutOfRange');
  }
  assert.equal(hex(caller), hex(ArrayFields.encode(expected)));
  buf.setSevenAt(0, 'long text');
  throwsReason(() => buf.setSevenAt(2, ''), 'IndexOutOfRange');
  throwsReason(() => buf.setSevenAt(0, /** @type {string} */ (/** @type {unknown} */ (1))), 'InvalidValue');
  expected.seven[0] = 'long text';
  assert.equal(hex(buf.$bytes), hex(ArrayFields.encode(expected)));
});

test('an element of a list is a level below the first', () => {
  /** @type {(count: number) => import('../src/structs/lists.js').Tree} */
  const tree = (count) => {
    /** @type {import('../src/structs/lists.js').Tree} */
    let tree = { value: 0, children: [] };
    for (let index = 1; index < count; index++) {
      tree = { value: 0, children: [tree] };
    }
    return tree;
  };
  const buf = TreeBuf.from(tree(2));
  buf.setChildrenAt(0, tree(MAX_LEVELS - 1));
  assert.equal(hex(buf.$bytes), hex(Tree.encode(tree(MAX_LEVELS))));
  throwsReason(() => buf.setChildrenAt(0, tree(MAX_LEVELS)), 'NestedTooDeep');
  assert.equal(hex(buf.$bytes), hex(Tree.encode(tree(MAX_LEVELS))));
});

test('a map & a set keep their order, & an absent one gets its first element', () => {
  /** @type {import('../src/structs/maps.js').MapFields} */
  const maps = {
    one: new Map([[3, 30n]]),
    two: new Map(),
    three: new Map(),
    four: new Map(),
    five: new Map(),
    seven: new Map(),
  };
  const mapBuf = MapFieldsBuf.from(maps);
  mapBuf.setOneEntry(1, 10n);
  mapBuf.setOneEntry(3, 33n);
  assert.equal(mapBuf.removeSixEntry('00112233-4455-6677-8899-aabbccddeeff'), false);
  mapBuf.setSixEntry('00112233-4455-6677-8899-aabbccddeeff', [1, 2]);
  const expected = {
    ...maps,
    one: new Map([
      [1, 10n],
      [3, 33n],
    ]),
    six: new Map([['00112233-4455-6677-8899-aabbccddeeff', [1, 2]]]),
  };
  assert.equal(hex(mapBuf.$bytes), hex(MapFields.encode(expected)));

  /** @type {import('../src/structs/sets.js').SetFields} */
  const sets = {
    one: new Set([7]),
    two: new Set(),
    three: new Set(),
    four: new Set(),
    five: new Set(),
    seven: new Set(),
    eight: new Set(),
  };
  const setBuf = SetFieldsBuf.from(sets);
  assert.equal(setBuf.addOneElement(2), true);
  assert.equal(setBuf.addOneElement(7), false);
  assert.equal(setBuf.removeOneElement(7), true);
  assert.equal(setBuf.addSixElement('00112233-4455-6677-8899-aabbccddeeff'), true);
  assert.equal(
    hex(setBuf.$bytes),
    hex(SetFields.encode({ ...sets, one: new Set([2]), six: new Set(['00112233-4455-6677-8899-aabbccddeeff']) })),
  );
});

test('a message sets the elements of its lists, arrays, sets & maps', () => {
  const buf = CollectionsBuf.from({});
  throwsReason(() => buf.setOneAt(0, 1), 'IndexOutOfRange');
  buf.setSevenEntry('k', 5);
  buf.one = [1, 2, 3];
  buf.setOneAt(2, 9);
  assert.equal(buf.addTenElement({ key: 'e' }), true);
  assert.ok(
    Collections.equals(buf.$decode(), { one: [1, 2, 9], seven: new Map([['k', 5]]), ten: new Set([{ key: 'e' }]) }),
  );
  assert.equal(buf.removeSevenEntry('k'), true);
  assert.equal(
    hex(buf.$bytes),
    hex(Collections.encode({ one: [1, 2, 9], seven: new Map(), ten: new Set([{ key: 'e' }]) })),
  );
});

/**
 * Moves the `point` through its mutable view, which any form of it is.
 *
 * @param {import('../src/structs/nested.js').PointViewMut} point
 */
function move(point) {
  point.x += 1;
  point.y = point.x * 2;
}

test('a mutable view sets the fixed-size fields of a native value, a mut & a buf alike', () => {
  /** @type {import('../src/structs/nested.js').Point} */
  const native = { x: 1, y: 0 };
  const caller = Point.encode(native);
  const buf = PointBuf.from(native);
  /** @type {import('../src/structs/nested.js').PointViewMut[]} */
  const views = [native, new PointMut(caller), buf];
  views.forEach(move);
  assert.deepEqual(native, { x: 2, y: 4 });
  assert.equal(hex(caller), hex(Point.encode(native)));
  assert.equal(hex(buf.$bytes), hex(Point.encode(native)));

  // a field whose view isn't its native value is set to a native value, and read as its view
  const fields = arrays();
  const arraysBuf = ArrayFieldsBuf.from(fields);
  /** @type {import('../src/structs/arrays.js').ArrayFieldsViewMut[]} */
  const arrayViews = [fields, arraysBuf];
  for (const view of arrayViews) {
    view.one = [view.one.at(2) ?? 0, 5, 6];
    view.five = [1, 2, 3, 4];
    assert.equal(view.seven.at(1), 'bc');
  }
  assert.equal(hex(arraysBuf.$bytes), hex(ArrayFields.encode(fields)));
});
