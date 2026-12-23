import assert from 'node:assert/strict';
import { test } from 'node:test';
import * as pp from 'proto-packet';
import { BoxedPoints } from '../src/boxing.ts';
import { Collections, CollectionsBuf, CollectionsRef, type CollectionsView } from '../src/messages/collections.ts';
import { ListCases } from '../src/variants/cases.ts';
import { ShapeTwo, ShapeTwoBuf, ShapeTwoRef, type ShapeTwoView } from '../src/variants/shapes.ts';
import { Empty } from '../src/structs/empty.ts';
import { ListFields, Tree } from '../src/structs/lists.ts';
import { Point, PointBuf, PointMut, PointRef, type PointView } from '../src/structs/nested.ts';
import { throwsReason, hex, checkView } from './support.ts';

/** Checks that the `builder` encodes as the `native` value of the `type`, and makes a buf of it. */
function checkBuilder<T>(
  type: pp.Type<T>,
  buf: pp.PacketClass<T, pp.PacketRef<T>>,
  builder: pp.Build<T>,
  native: T,
): void {
  const encoded: string = hex(type.encode(native));
  assert.equal(hex(type.encode(builder)), encoded);
  assert.deepEqual(type.decode(type.encode(builder)), native);
  assert.equal(hex(buf.from(builder).$bytes), encoded);
}

/** Gets the builder of the `tree`, with its children mapped by the function itself. */
function treeBuilder(tree: Tree): pp.Build<Tree> {
  return { value: tree.value, children: pp.mapList(tree.children, treeBuilder) };
}

test("a list of a builder is mapped from the program's elements", (): void => {
  const numbers: Uint8Array = Uint8Array.of(1, 2, 255);
  const keys: string[] = ['a', '', 'long text'];
  const items: [string, number][] = [
    ['k', 1],
    ['', 0xffff_ffff],
  ];
  checkBuilder(
    Collections,
    CollectionsBuf,
    {
      one: pp.mapList(numbers, (number: number): number => number),
      two: pp.mapList(keys, (key: string): string => key),
      three: pp.mapList(items, ([key, value]: [string, number]) => ({ key, value })),
    },
    {
      one: [1, 2, 255],
      two: keys,
      three: [
        { key: 'k', value: 1 },
        { key: '', value: 0xffff_ffff },
      ],
    },
  );

  // a mapped list without elements is still present
  const none: number[] = [];
  checkBuilder(
    Collections,
    CollectionsBuf,
    { one: pp.mapList(none, (number: number): number => number), two: pp.mapList(none, (): string => '') },
    { one: [], two: [] },
  );

  // each kind of element
  const native: ListFields = {
    one: [1, 2, 0xffff_ffff],
    two: [true, false],
    three: ['a', '', 'long text'],
    four: [
      { x: 1, y: 2 },
      { x: 3, y: 4 },
    ],
    five: [
      { one: '00000000-0000-0000-0000-000000000002', two: 'x' },
      { one: '00000000-0000-0000-0000-000000000000', two: '' },
    ],
    six: [Uint8Array.of(1, 2), new Uint8Array(), new Uint8Array(5).fill(9)],
    seven: [5],
    eight: [{}, {}],
  };
  assert.equal(
    hex(
      ListFields.encode({
        one: pp.mapList(native.one, (number: number): number => number),
        two: pp.mapList(native.two, (flag: boolean): boolean => flag),
        three: pp.mapList(native.three, (text: string): string => text),
        four: pp.mapList(native.four, (point: Point): Point => point),
        five: pp.mapList(native.five, ({ one, two }) => ({ one, two })),
        six: pp.mapList(native.six, (bytes: Uint8Array): Uint8Array => bytes),
        seven: pp.mapList(native.seven!, (number: number): number => number),
        eight: pp.mapList(native.eight, (): Empty => ({})),
      }),
    ),
    hex(ListFields.encode(native)),
  );

  // a builder with a list of itself, mapped by a function that calls itself
  const tree: Tree = {
    value: 1,
    children: [
      {
        value: 2,
        children: [
          { value: 3, children: [] },
          { value: 4, children: [] },
        ],
      },
      { value: 5, children: [] },
    ],
  };
  assert.equal(hex(Tree.encode(treeBuilder(tree))), hex(Tree.encode(tree)));

  // a list of builders of a fixed size, which are written back to back
  const points: Point[] = [
    { x: 1, y: 2 },
    { x: 0x7fff_ffff, y: 0 },
  ];
  assert.equal(
    hex(BoxedPoints.encode({ points: pp.mapList(points, (point: Point) => ({ point })) })),
    hex(BoxedPoints.encode({ points: points.map((point: Point) => ({ point })) })),
  );

  // a case of a variant
  checkBuilder(
    ShapeTwo,
    ShapeTwoBuf,
    { case: 'Polygon', value: pp.mapList(Uint8Array.of(3, 4), (side: number): number => side) },
    { case: 'Polygon', value: [3, 4] },
  );
});

test('a mapped set & a mapped map are in order, with as many elements as their size', (): void => {
  const names: Map<string, number> = new Map([
    ['a', 1],
    ['b', 2],
  ]);
  assert.equal(
    hex(ListCases.encode({ case: 'Three', value: pp.mapMap(names, ([key, value]: [string, number]) => [key, value]) })),
    hex(ListCases.encode({ case: 'Three', value: names })),
  );
  assert.equal(
    hex(ListCases.encode({ case: 'Four', value: pp.mapSet(['a', 'b'], (text: string): string => text.toUpperCase()) })),
    hex(ListCases.encode({ case: 'Four', value: new Set(['B', 'A']) })),
  );

  // the keys and elements must each be before the next
  for (const keys of [
    ['b', 'a'],
    ['a', 'a'],
  ]) {
    const entries: [string, number][] = keys.map((key: string): [string, number] => [key, 1]);
    throwsReason(() => ListCases.encode({ case: 'Three', value: pp.mapMap(entries, (entry) => entry) }), 'InvalidMap');
    throwsReason(() => ListCases.encode({ case: 'Four', value: pp.mapSet(keys, (key: string) => key) }), 'InvalidSet');
  }

  // the elements of the program must be as many as their length or their size
  const short: pp.Elements<number> = {
    length: 3,
    *[Symbol.iterator]() {
      yield 1;
    },
  };
  const long: pp.Elements<number> = {
    size: 1,
    *[Symbol.iterator]() {
      yield* [1, 2];
    },
  };
  throwsReason(
    () => Collections.encode({ one: pp.mapList(short, (number: number): number => number) }),
    'InvalidValue',
  );
  throwsReason(() => Collections.encode({ one: pp.mapList(long, (number: number): number => number) }), 'InvalidValue');
});

test('each form of a type has its view, which narrows a variant by its case', (): void => {
  const point: Point = { x: 1, y: 2 };
  const bytes: Uint8Array = Point.encode(point);
  const points: PointView[] = [point, new PointRef(bytes), new PointMut(bytes.slice()), new PointBuf(bytes)];
  for (const view of points) {
    assert.deepEqual([view.x, view.y], [1, 2]);
  }

  const collections: Collections = { one: [1], seven: new Map([['a', 1]]), ten: new Set([{ key: 'k' }]) };
  const encoded: Uint8Array = Collections.encode(collections);
  const views: CollectionsView[] = [collections, new CollectionsRef(encoded), new CollectionsBuf(encoded)];
  for (const view of views) {
    assert.equal(view.one?.at(0), 1);
    assert.equal(view.seven?.get('a'), 1);
  }
  checkView(collections, views[1], hex(encoded));

  // a ref finds a set's element by its value, where a native `Set` finds the same object
  assert.ok(new CollectionsRef(encoded).ten?.has({ key: 'k' }));
  assert.ok(!collections.ten?.has({ key: 'k' }));

  const shape: ShapeTwo = { case: 'Square', value: { x: 3, y: 4 } };
  const shapes: ShapeTwoView[] = [shape, new ShapeTwoRef(ShapeTwo.encode(shape)), ShapeTwoBuf.from(shape)];
  for (const view of shapes) {
    assert.ok(view.case === 'Square');
    assert.equal(view.value.y, 4);
  }

  // the value of a variant's ref and buf is typed as the ref of the case's value
  const forms: ShapeTwoRef[] = [new ShapeTwoRef(ShapeTwo.encode(shape)), ShapeTwoBuf.from(shape)];
  for (const form of forms) {
    assert.ok(form.case === 'Square');
    const corner: PointRef = form.value;
    assert.equal(hex(corner.$bytes), hex(Point.encode({ x: 3, y: 4 })));
  }
});

test('the setters of a form are in place where the size of a field is fixed', (): void => {
  // a mut sets the fixed-size fields of a struct in the caller's bytes
  const bytes: Uint8Array = Point.encode({ x: 1, y: 2 });
  const mut: PointMut = new PointMut(bytes);
  mut.x = 5;
  assert.equal(hex(bytes), hex(Point.encode({ x: 5, y: 2 })));

  // a value that isn't one of the field leaves the bytes as they were
  throwsReason(() => {
    mut.y = -1;
  }, 'InvalidValue');
  assert.equal(hex(bytes), hex(Point.encode({ x: 5, y: 2 })));

  // a present field of a fixed size is set in place, and a field that is added writes the bytes anew
  const buf: CollectionsBuf = CollectionsBuf.from({ four: [1, 2, 3] });
  const before: ArrayBufferLike = buf.$bytes.buffer;
  buf.four = [4, 5, 6];
  assert.equal(buf.$bytes.buffer, before);
  buf.one = [7];
  assert.notEqual(buf.$bytes.buffer, before);
  throwsReason(() => {
    buf.four = [1, 2];
  }, 'InvalidValue');
  assert.equal(hex(buf.$bytes), hex(Collections.encode({ one: [7], four: [4, 5, 6] })));
  assert.deepEqual(buf.$decode(), { one: [7], four: [4, 5, 6] });
});
