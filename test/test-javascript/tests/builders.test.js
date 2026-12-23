import assert from 'node:assert/strict';
import { test } from 'node:test';
import { mapList, mapMap, mapSet } from 'proto-packet';
import { Collections, CollectionsBuf, CollectionsRef } from '../src/messages/collections.js';
import { Tree } from '../src/structs/lists.js';
import { Point, PointBuf, PointMut, PointRef } from '../src/structs/nested.js';
import { ListCases } from '../src/variants/cases.js';
import { ShapeTwo, ShapeTwoBuf, ShapeTwoRef } from '../src/variants/shapes.js';
import { hex, throwsReason } from './support.js';

/**
 * Gets the builder of the `tree`, with its children mapped by the function itself.
 *
 * @param {import('../src/structs/lists.js').Tree} tree
 * @returns {import('proto-packet').Build<import('../src/structs/lists.js').Tree>}
 */
function treeBuilder(tree) {
  return { value: tree.value, children: mapList(tree.children, treeBuilder) };
}

test("a list, a set & a map of a builder are mapped from the program's elements", () => {
  /** @type {[string, number][]} */
  const items = [
    ['k', 1],
    ['', 0xffff_ffff],
  ];
  const builder = CollectionsBuf.from({
    one: mapList(Uint8Array.of(1, 2, 255), (number) => number),
    three: mapList(items, ([key, value]) => ({ key, value })),
  });
  assert.deepEqual(builder.$decode(), {
    one: [1, 2, 255],
    three: [
      { key: 'k', value: 1 },
      { key: '', value: 0xffff_ffff },
    ],
  });

  /** @type {import('../src/structs/lists.js').Tree} */
  const tree = {
    value: 1,
    children: [
      { value: 2, children: [{ value: 3, children: [] }] },
      { value: 4, children: [] },
    ],
  };
  assert.equal(hex(Tree.encode(treeBuilder(tree))), hex(Tree.encode(tree)));

  const names = new Map([
    ['a', 1],
    ['b', 2],
  ]);
  assert.equal(
    hex(ListCases.encode({ case: 'Three', value: mapMap(names, ([key, value]) => [key, value]) })),
    hex(ListCases.encode({ case: 'Three', value: names })),
  );
  throwsReason(
    () => ListCases.encode({ case: 'Three', value: mapMap(names, ([key, value]) => [key === 'a' ? 'z' : 'y', value]) }),
    'InvalidMap',
  );
  throwsReason(() => ListCases.encode({ case: 'Four', value: mapSet(['b', 'a'], (key) => key) }), 'InvalidSet');
});

test('each form of a type has its view, which narrows a variant by its case', () => {
  /** @type {import('../src/structs/nested.js').Point} */
  const point = { x: 1, y: 2 };
  const bytes = Point.encode(point);
  /** @type {import('../src/structs/nested.js').PointView[]} */
  const points = [point, new PointRef(bytes), new PointMut(bytes.slice()), new PointBuf(bytes)];
  for (const view of points) {
    assert.deepEqual([view.x, view.y], [1, 2]);
  }

  /** @type {import('../src/messages/collections.js').Collections} */
  const collections = { one: [1], seven: new Map([['a', 1]]), ten: new Set([{ key: 'k' }]) };
  const encoded = Collections.encode(collections);
  /** @type {import('../src/messages/collections.js').CollectionsView[]} */
  const views = [collections, new CollectionsRef(encoded), new CollectionsBuf(encoded)];
  for (const view of views) {
    assert.equal(view.one?.at(0), 1);
    assert.equal(view.seven?.get('a'), 1);
  }
  assert.ok(new CollectionsRef(encoded).ten?.has({ key: 'k' }));

  /** @type {import('../src/variants/shapes.js').ShapeTwo} */
  const shape = { case: 'Square', value: { x: 3, y: 4 } };
  /** @type {import('../src/variants/shapes.js').ShapeTwoView[]} */
  const shapes = [shape, new ShapeTwoRef(ShapeTwo.encode(shape)), ShapeTwoBuf.from(shape)];
  for (const view of shapes) {
    assert.ok(view.case === 'Square');
    assert.equal(view.value.y, 4);
  }

  // the value of a variant's ref and buf is typed as the ref of the case's value
  /** @type {import('../src/variants/shapes.js').ShapeTwoRef[]} */
  const forms = [new ShapeTwoRef(ShapeTwo.encode(shape)), ShapeTwoBuf.from(shape)];
  for (const form of forms) {
    assert.ok(form.case === 'Square');
    /** @type {import('../src/structs/nested.js').PointRef} */
    const corner = form.value;
    assert.equal(hex(corner.$bytes), hex(Point.encode({ x: 3, y: 4 })));
  }
});

test('the setters of a form are in place where the size of a field is fixed', () => {
  const bytes = Point.encode({ x: 1, y: 2 });
  const mut = new PointMut(bytes);
  mut.x = 5;
  assert.equal(hex(bytes), hex(Point.encode({ x: 5, y: 2 })));
  throwsReason(() => {
    mut.y = -1;
  }, 'InvalidValue');
  assert.equal(hex(bytes), hex(Point.encode({ x: 5, y: 2 })));

  const buf = CollectionsBuf.from({ four: [1, 2, 3] });
  const before = buf.$bytes.buffer;
  buf.four = [4, 5, 6];
  assert.equal(buf.$bytes.buffer, before);
  buf.one = [7];
  assert.notEqual(buf.$bytes.buffer, before);
  assert.deepEqual(buf.$decode(), { one: [7], four: [4, 5, 6] });
});
