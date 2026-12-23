import assert from 'node:assert/strict';
import { test, type TestContext } from 'node:test';
import { isDeepStrictEqual } from 'node:util';
import { MAX_LEVELS, PacketRef, type Type } from 'proto-packet';
import { Collections, CollectionsBuf, type Entry } from '../src/messages/collections.ts';
import { ArrayFields, ArrayFieldsBuf, ArrayFieldsMut } from '../src/structs/arrays.ts';
import { Tree, TreeBuf } from '../src/structs/lists.ts';
import { MapFields, MapFieldsBuf } from '../src/structs/maps.ts';
import type { Point } from '../src/structs/nested.ts';
import { SetFields, SetFieldsBuf } from '../src/structs/sets.ts';
import { builderOf, bytes, type Forms, formsOf, hex, readVectors, throwsReason } from './support.ts';

/** The kinds of element setters, by the pattern of their names. */
const KINDS: readonly [RegExp, Kind][] = [
  [/^set(.+)At$/, 'at'],
  [/^set(.+)Entry$/, 'entry'],
  [/^remove(.+)Entry$/, 'removeEntry'],
  [/^add(.+)Element$/, 'add'],
  [/^remove(.+)Element$/, 'remove'],
];

/** The kind of an element setter: of a list or an array, of a map, or of a set. */
type Kind = 'at' | 'entry' | 'removeEntry' | 'add' | 'remove';

/** An element setter of a form: its name, its kind and the name of its field. */
type Setter = [string, Kind, string];

/** Gets the element setters of the `prototype` and the prototypes above it. */
function settersOf(prototype: object): Setter[] {
  const setters: Setter[] = [];
  for (let at: object | null = prototype; at !== null && at !== PacketRef.prototype; at = Object.getPrototypeOf(at)) {
    for (const [name, descriptor] of Object.entries(Object.getOwnPropertyDescriptors(at))) {
      const kind: [RegExp, Kind] | undefined = KINDS.find(([pattern]: [RegExp, Kind]): boolean => pattern.test(name));
      if (typeof descriptor.value === 'function' && kind !== undefined) {
        const field: string = kind[0].exec(name)![1]!;
        setters.push([name, kind[1], field[0]!.toLowerCase() + field.slice(1)]);
      }
    }
  }
  return setters;
}

/** Calls the `method` of the `target` with the `args`, and gets its result. */
function call(target: unknown, method: string, ...args: unknown[]): unknown {
  return (target as Record<string, (...args: unknown[]) => unknown>)[method]!(...args);
}

/** Gets the key of the `collection` that is deeply equal to the `key`, or `undefined` when it has none. */
function keyOf(collection: Set<unknown> | Map<unknown, unknown>, key: unknown): unknown {
  return [...collection.keys()].find((other: unknown): boolean => isDeepStrictEqual(other, key));
}

/** Gets the encodings of the vectors, by the schema names of their types. */
function encodingsByType(): Map<string, Uint8Array[]> {
  const encodings: Map<string, Uint8Array[]> = new Map();
  for (const vector of readVectors()) {
    const list: Uint8Array[] = encodings.get(vector.type) ?? [];
    list.push(bytes(vector.hex));
    encodings.set(vector.type, list);
  }
  return encodings;
}

/**
 * Sets each element of the `field` of the `native` value and of its `form` with the `method`, to an element of `other`.
 *
 * - The form is checked to be the encoding of the native value after each element, by the `encoded` bytes.
 * - An element past the last one, and any element of an absent field, fails and changes nothing.
 */
function setEach(
  type: Type<unknown>,
  native: Record<string, unknown>,
  form: PacketRef<unknown>,
  encoded: () => Uint8Array,
  [method, , field]: Setter,
  other: Record<string, unknown>,
): void {
  const values: unknown[] = (other[field] as unknown[] | undefined) ?? [];
  if (values.length === 0) {
    return;
  }
  const elements: unknown[] = (native[field] as unknown[] | undefined) ?? [];
  for (let index: number = 0; index < elements.length; index++) {
    const value: unknown = values[index % values.length];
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
 * Edits the map or the set `field` of the `native` value and of its `buf` with the `setter`, with the elements of
 * `other`.
 *
 * - An entry setter and an element adder add the entries or the elements of `other`.
 * - A remover removes each entry or element of the field, and then one that isn't there.
 */
function editEach(
  type: Type<unknown>,
  native: Record<string, unknown>,
  buf: PacketRef<unknown>,
  [method, kind, field]: Setter,
  other: Record<string, unknown>,
): void {
  const check = (message: string): void => assert.equal(hex(buf.$bytes), hex(type.encode(native)), message);
  const theirs: Set<unknown> | Map<unknown, unknown> | undefined = other[field] as Set<unknown> | undefined;
  if (kind === 'entry' || kind === 'add') {
    for (const element of theirs ?? []) {
      const ours: Set<unknown> | Map<unknown, unknown> = (native[field] ??= kind === 'add' ? new Set() : new Map()) as
        Set<unknown> | Map<unknown, unknown>;
      if (kind === 'entry') {
        const [key, value]: [unknown, unknown] = element as [unknown, unknown];
        (ours as Map<unknown, unknown>).set(keyOf(ours, key) ?? key, value);
        assert.equal(call(buf, method, key, builderOf(value)), undefined);
      } else {
        const isNew: boolean = keyOf(ours, element) === undefined;
        (ours as Set<unknown>).add(keyOf(ours, element) ?? element);
        assert.equal(call(buf, method, element), isNew);
      }
      check(method);
    }
    return;
  }
  const ours: Set<unknown> | Map<unknown, unknown> | undefined = native[field] as Set<unknown> | undefined;
  for (const key of [...(ours?.keys() ?? [])]) {
    ours!.delete(key);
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

test('a buf sets each element of a field to an element of another vector of its type', async (t: TestContext): Promise<void> => {
  let count: number = 0;
  for (const [name, encodings] of encodingsByType()) {
    const forms: Forms | undefined = await formsOf(name);
    if (forms === undefined) {
      continue;
    }
    for (const setter of settersOf(forms.buf.prototype)) {
      for (const from of encodings) {
        for (const to of encodings) {
          count++;
          const native: Record<string, unknown> = forms.type.decode(from) as Record<string, unknown>;
          const other: Record<string, unknown> = forms.type.decode(to) as Record<string, unknown>;
          const buf: PacketRef<unknown> = new forms.buf(from);
          if (setter[1] === 'at') {
            setEach(forms.type, native, buf, (): Uint8Array => buf.$bytes, setter, other);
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

test("a mut sets each element of a fixed-size array in the caller's bytes", async (t: TestContext): Promise<void> => {
  let count: number = 0;
  for (const [name, encodings] of encodingsByType()) {
    const forms: Forms | undefined = await formsOf(name);
    if (forms?.mut === undefined) {
      continue;
    }
    for (const setter of settersOf(forms.mut.prototype)) {
      assert.equal(setter[1], 'at', `${name}.${setter[0]}`);
      for (const from of encodings) {
        for (const to of encodings) {
          count++;
          const native: Record<string, unknown> = forms.type.decode(from) as Record<string, unknown>;
          const caller: Uint8Array = from.slice();
          const mut: PacketRef<unknown> = new forms.mut(caller);
          setEach(
            forms.type,
            native,
            mut,
            (): Uint8Array => caller,
            setter,
            forms.type.decode(to) as Record<string, unknown>,
          );
        }
      }
    }
  }
  assert.ok(count > 0);
  t.diagnostic(`${count} edits`);
});

/** The `ArrayFields` the tests set the elements of. */
function arrays(): ArrayFields {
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

test('an element of an array in the header is set in place, & of the tail by writing the field again', (): void => {
  const expected: ArrayFields = arrays();
  expected.one[1] = 9;
  expected.two[1] = true;
  expected.three[0] = { x: 7, y: 7 };
  expected.four[1] = Uint8Array.of(0, 0, 0);

  // a mut sets an element in the caller's bytes, and a buf in its own
  const caller: Uint8Array = ArrayFields.encode(arrays());
  const buf: ArrayFieldsBuf = ArrayFieldsBuf.from(arrays());
  for (const encoded of [new ArrayFieldsMut(caller), buf]) {
    encoded.setOneAt(1, 9);
    encoded.setTwoAt(1, true);
    encoded.setThreeAt(0, { x: 7, y: 7 });
    encoded.setFourAt(1, Uint8Array.of(0, 0, 0));
    throwsReason(() => encoded.setOneAt(3, 0), 'IndexOutOfRange');
    throwsReason(() => encoded.setTwoAt(2, true), 'IndexOutOfRange');
  }
  assert.equal(hex(caller), hex(ArrayFields.encode(expected)));
  assert.equal(hex(buf.$bytes), hex(ArrayFields.encode(expected)));

  // an element of the tail is set by writing the field again
  buf.setSixAt(1, [9, 9]);
  buf.setSevenAt(0, 'long text');
  throwsReason(() => buf.setSixAt(2, [0, 0]), 'IndexOutOfRange');
  throwsReason(() => buf.setSevenAt(2, ''), 'IndexOutOfRange');
  expected.six[1] = [9, 9];
  expected.seven[0] = 'long text';
  assert.equal(hex(buf.$bytes), hex(ArrayFields.encode(expected)));
  assert.ok(new ArrayFieldsBuf(buf.$bytes));
});

test('an absent array has no elements, & a present one is set in every form', (): void => {
  const buf: ArrayFieldsBuf = ArrayFieldsBuf.from(arrays());
  throwsReason(() => new ArrayFieldsMut(ArrayFields.encode(arrays())).setFiveAt(0, 1), 'IndexOutOfRange');
  throwsReason(() => buf.setFiveAt(0, 1), 'IndexOutOfRange');
  throwsReason(() => buf.setEightAt(0, Uint8Array.of(1)), 'IndexOutOfRange');
  assert.equal(hex(buf.$bytes), hex(ArrayFields.encode(arrays())));

  const present: ArrayFields = { ...arrays(), five: [1, 2, 3, 4], eight: [Uint8Array.of(1), Uint8Array.of(2)] };
  const expected: ArrayFields = { ...present, five: [1, 9, 3, 4], eight: [Uint8Array.of(7, 7), Uint8Array.of(2)] };
  const caller: Uint8Array = ArrayFields.encode(present);
  new ArrayFieldsMut(caller).setFiveAt(1, 9);
  const presentBuf: ArrayFieldsBuf = ArrayFieldsBuf.from(present);
  presentBuf.setFiveAt(1, 9);
  presentBuf.setEightAt(0, Uint8Array.of(7, 7));
  assert.equal(hex(caller), hex(ArrayFields.encode({ ...present, five: [1, 9, 3, 4] })));
  assert.equal(hex(presentBuf.$bytes), hex(ArrayFields.encode(expected)));
});

test('a rejected element changes nothing', (): void => {
  const buf: ArrayFieldsBuf = ArrayFieldsBuf.from(arrays());
  const before: string = hex(buf.$bytes);
  throwsReason(() => buf.setOneAt(-1, 0), 'IndexOutOfRange');
  throwsReason(() => buf.setOneAt(0.5, 0), 'IndexOutOfRange');
  throwsReason(() => buf.setOneAt('0' as unknown as number, 0), 'IndexOutOfRange');
  throwsReason(() => buf.setTwoAt(0, 1 as unknown as boolean), 'InvalidValue');
  throwsReason(() => buf.setThreeAt(0, { x: -1, y: 0 }), 'InvalidValue');
  throwsReason(() => buf.setFourAt(0, Uint8Array.of(1)), 'InvalidValue');
  throwsReason(() => buf.setSixAt(0, [1]), 'InvalidValue');
  throwsReason(() => buf.setSevenAt(0, '\ud800'), 'InvalidValue');
  assert.equal(hex(buf.$bytes), before);

  const collections: CollectionsBuf = CollectionsBuf.from({ one: [1], seven: new Map([['k', 1]]) });
  const encoded: string = hex(collections.$bytes);
  throwsReason(() => collections.setOneAt(0, -1), 'InvalidValue');
  throwsReason(() => collections.setSevenEntry('k', -1), 'InvalidValue');
  throwsReason(() => collections.setSevenEntry(1 as unknown as string, 1), 'InvalidValue');
  assert.equal(collections.removeSevenEntry(1 as unknown as string), false);
  assert.equal(hex(collections.$bytes), encoded);
});

test('an element of a list is a level below the first', (): void => {
  const tree = (count: number): Tree => {
    let tree: Tree = { value: 0, children: [] };
    for (let index: number = 1; index < count; index++) {
      tree = { value: 0, children: [tree] };
    }
    return tree;
  };
  const buf: TreeBuf = TreeBuf.from(tree(2));
  buf.setChildrenAt(0, tree(MAX_LEVELS - 1));
  assert.equal(hex(buf.$bytes), hex(Tree.encode(tree(MAX_LEVELS))));
  throwsReason(() => buf.setChildrenAt(0, tree(MAX_LEVELS)), 'NestedTooDeep');
  assert.equal(hex(buf.$bytes), hex(Tree.encode(tree(MAX_LEVELS))));
});

/** Gets the `MapFields` with the `one`, the `two` and the `seven` maps, and the rest empty. */
function maps(one: [number, bigint][], two: [string, string][], seven: number[]): MapFields {
  return {
    one: new Map(one),
    two: new Map(two),
    three: new Map(),
    four: new Map(),
    five: new Map(),
    seven: new Map(seven.map((key: number): [number, object] => [key, {}])),
  };
}

test('a key is added to a map in order, & a key that is there gets the new value', (): void => {
  const buf: MapFieldsBuf = MapFieldsBuf.from(
    maps(
      [
        [1, 10n],
        [3, 30n],
      ],
      [['b', 'x']],
      [4],
    ),
  );
  for (const [key, value] of [
    [2, 20n],
    [3, 33n],
    [0, 0n],
    [9, 2n ** 64n - 1n],
  ] as [number, bigint][]) {
    buf.setOneEntry(key, value);
  }
  buf.setTwoEntry('a', 'y');
  const point: Point = { x: 1, y: 2 };
  buf.setThreeEntry(point, { one: '00112233-4455-6677-8899-aabbccddeeff', two: 'v' });
  buf.setFourEntry(Uint8Array.of(1), ['a', 'b']);
  buf.setFiveEntry(1, new Map([[2, true]]));
  buf.setSevenEntry(2, {});
  const expected: MapFields = {
    ...maps(
      [
        [0, 0n],
        [1, 10n],
        [2, 20n],
        [3, 33n],
        [9, 2n ** 64n - 1n],
      ],
      [
        ['a', 'y'],
        ['b', 'x'],
      ],
      [2, 4],
    ),
    three: new Map([[point, { one: '00112233-4455-6677-8899-aabbccddeeff', two: 'v' }]]),
    four: new Map([[Uint8Array.of(1), ['a', 'b']]]),
    five: new Map([[1, new Map([[2, true]])]]),
  };
  assert.equal(hex(buf.$bytes), hex(MapFields.encode(expected)));

  // a removed key is gone, and a key that isn't there changes nothing
  assert.equal(buf.removeOneEntry(1), true);
  assert.equal(buf.removeOneEntry(5), false);
  assert.equal(buf.removeTwoEntry('a'), true);
  assert.equal(buf.removeTwoEntry('b'), true);
  assert.equal(buf.removeThreeEntry({ x: 1, y: 2 }), true);
  expected.one.delete(1);
  expected.two.clear();
  expected.three.clear();
  assert.equal(hex(buf.$bytes), hex(MapFields.encode(expected)));
  assert.ok(new MapFieldsBuf(buf.$bytes));
});

test('an absent map gets its first entry, & a key is never removed from it', (): void => {
  const buf: MapFieldsBuf = MapFieldsBuf.from(maps([], [], []));
  const key: string = '00112233-4455-6677-8899-aabbccddeeff';
  assert.equal(buf.removeSixEntry(key), false);
  assert.equal(buf.six, undefined);
  buf.setSixEntry(key, [1, 2]);
  assert.equal(hex(buf.$bytes), hex(MapFields.encode({ ...maps([], [], []), six: new Map([[key, [1, 2]]]) })));

  // removing the last entry leaves an empty map
  assert.equal(buf.removeSixEntry(key), true);
  assert.equal(hex(buf.$bytes), hex(MapFields.encode({ ...maps([], [], []), six: new Map() })));
  assert.ok(new MapFieldsBuf(buf.$bytes));
});

test('an element is added to a set in order, & an element that is there is not added again', (): void => {
  const empty: SetFields = {
    one: new Set([7]),
    two: new Set(['a']),
    three: new Set(),
    four: new Set(),
    five: new Set(),
    seven: new Set([{}]),
    eight: new Set(),
  };
  const buf: SetFieldsBuf = SetFieldsBuf.from(empty);
  assert.equal(buf.addTwoElement('b'), true);
  assert.equal(buf.addTwoElement('b'), false);
  assert.equal(buf.addTwoElement('c'), true);
  assert.equal(buf.removeTwoElement('c'), true);
  assert.equal(buf.removeTwoElement('c'), false);
  assert.equal(buf.removeOneElement(7), true);
  assert.equal(buf.removeOneElement(7), false);
  assert.equal(buf.addThreeElement({ x: 3, y: 4 }), true);
  assert.equal(buf.addThreeElement({ x: 1, y: 2 }), true);
  assert.equal(buf.addFiveElement(new Set([2])), true);
  assert.equal(buf.removeSevenElement({}), true);
  assert.equal(buf.addEightElement(true), true);
  assert.equal(buf.addEightElement(false), true);
  assert.equal(buf.addEightElement(true), false);
  assert.equal(buf.removeSixElement('00112233-4455-6677-8899-aabbccddeeff'), false);
  assert.equal(buf.addSixElement('00112233-4455-6677-8899-aabbccddeeff'), true);
  const expected: SetFields = {
    one: new Set(),
    two: new Set(['a', 'b']),
    three: new Set([
      { x: 1, y: 2 },
      { x: 3, y: 4 },
    ]),
    four: new Set(),
    five: new Set([new Set([2])]),
    six: new Set(['00112233-4455-6677-8899-aabbccddeeff']),
    seven: new Set(),
    eight: new Set([false, true]),
  };
  assert.equal(hex(buf.$bytes), hex(SetFields.encode(expected)));
  assert.ok(new SetFieldsBuf(buf.$bytes));
});

test('a message sets the elements of its lists, arrays, sets & maps', (): void => {
  const buf: CollectionsBuf = CollectionsBuf.from({});

  // an absent field has no elements, and an absent map or set gets its first one
  throwsReason(() => buf.setOneAt(0, 1), 'IndexOutOfRange');
  throwsReason(() => buf.setFourAt(0, 1), 'IndexOutOfRange');
  assert.equal(buf.removeTenElement({}), false);
  assert.equal(buf.one, undefined);
  buf.setSevenEntry('k', 5);
  assert.equal(buf.addTenElement({ key: 'e' }), true);

  buf.one = [1, 2, 3];
  buf.setOneAt(2, 9);
  buf.two = ['a', 'b'];
  buf.setTwoAt(0, 'long');
  buf.three = [{}];
  const entry: Entry = { key: 'e', value: 4 };
  buf.setThreeAt(0, entry);
  buf.four = [1, 2, 3];
  buf.setFourAt(1, 7);
  buf.five = new Array<boolean>(10).fill(false);
  buf.setFiveAt(9, true);
  buf.nine = [{}, {}];
  buf.setNineAt(1, entry);
  buf.setEightEntry(entry, {});
  const expected: Collections = {
    one: [1, 2, 9],
    two: ['long', 'b'],
    three: [entry],
    four: [1, 7, 3],
    five: [...new Array<boolean>(9).fill(false), true],
    seven: new Map([['k', 5]]),
    eight: new Map([[entry, {}]]),
    nine: [{}, entry],
    ten: new Set([{ key: 'e' }]),
  };
  assert.ok(Collections.equals(buf.$decode(), expected));
  assert.equal(hex(buf.$bytes), hex(Collections.encode(expected)));

  // removing the last entry leaves an empty map
  assert.equal(buf.removeSevenEntry('k'), true);
  assert.equal(buf.removeEightEntry({ key: 'e', value: 4 }), true);
  assert.equal(buf.removeTenElement({ key: 'e' }), true);
  const emptied: Collections = { ...expected, seven: new Map(), eight: new Map(), ten: new Set() };
  assert.equal(hex(buf.$bytes), hex(Collections.encode(emptied)));
  assert.ok(new CollectionsBuf(buf.$bytes));
});
