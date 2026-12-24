import assert from 'node:assert/strict';
import { test } from 'node:test';
import * as pp from 'proto-packet';
import { Sizes, SizesRef } from '../src/deprecated.ts';
import { GreetRequest, GreetRequestRef } from '../src/services.ts';
import { Point } from '../src/structs/nested.ts';
import { throwsReason } from './support.ts';

/** Removes the field with the `tag` from the bytes of a message of any type. */
function redact<T>(type: pp.Message<T>, bytes: Uint8Array, tag: number): Uint8Array {
  const value: T = type.decode(bytes);
  type.clearField(value, tag);
  return type.encode(value);
}

test('a struct lists its fields, and gets and sets them by name', (): void => {
  assert.deepEqual(Point.fields, [
    { name: 'x', property: 'x', tag: undefined, optional: false },
    { name: 'y', property: 'y', tag: undefined, optional: false },
  ]);
  const point: Point = { x: 1, y: 2 };
  assert.equal(Point.getField(point, 'y'), 2);
  Point.setField(point, 'y', 7);
  assert.deepEqual(point, { x: 1, y: 7 });
  throwsReason((): unknown => Point.getField(point, 'z'), 'InvalidValue');
  throwsReason((): void => Point.setField(point, 'constructor', 1), 'InvalidValue');
});

test('a field is found by its schema name, and not by the name of its property', (): void => {
  const sizes: Sizes = { width: 1, oldWidth: 2, oldNames: [] };
  assert.deepEqual(
    Sizes.fields.map((field: pp.FieldInfo): string => `${field.name} ${field.property}`),
    ['width width', 'old_width oldWidth', 'old_names oldNames'],
  );
  assert.equal(Sizes.getField(sizes, 'old_width'), 2);
  throwsReason((): unknown => Sizes.getField(sizes, 'oldWidth'), 'InvalidValue');

  // a ref has the same fields
  assert.equal(Sizes.getField(new SizesRef(Sizes.encode(sizes)), 'old_width'), 2);
});

test('a message gets, sets and removes its fields by name and by tag', (): void => {
  assert.deepEqual(GreetRequest.fields, [{ name: 'name', property: 'name', tag: 1, optional: true }]);
  const request: GreetRequest = {};
  assert.equal(GreetRequest.getField(request, 1), undefined);
  GreetRequest.setField(request, 1, 'Ada');
  assert.equal(GreetRequest.getField(request, 'name'), 'Ada');
  assert.ok(GreetRequest.clearField(request, 'name'));
  assert.ok(!GreetRequest.clearField(request, 1));
  assert.deepEqual(request, {});
  throwsReason((): unknown => GreetRequest.getField(request, 'title'), 'InvalidValue');
  for (const tag of [0, -1, 1.5, 65_536]) {
    throwsReason((): unknown => GreetRequest.getField(request, tag), 'InvalidValue');
  }
});

test('a message keeps its unknown fields in tag order, and removes them by tag', (): void => {
  const request: GreetRequest = { name: 'Ada' };
  for (const tag of [9, 3, 70, 5]) {
    GreetRequest.setField(request, tag, Uint8Array.of(tag));
  }
  GreetRequest.setField(request, 5, Uint8Array.of(55));
  assert.deepEqual(request.$unknown, [
    { tag: 3, bytes: Uint8Array.of(3) },
    { tag: 5, bytes: Uint8Array.of(55) },
    { tag: 9, bytes: Uint8Array.of(9) },
    { tag: 70, bytes: Uint8Array.of(70) },
  ]);
  throwsReason((): void => GreetRequest.setField(request, 4, 'text'), 'InvalidValue');

  // any message drops a field its schema doesn't have, and keeps the others
  const bytes: Uint8Array = redact(GreetRequest, GreetRequest.encode(request), 9);
  const kept: GreetRequest = GreetRequest.decode(bytes);
  assert.equal(GreetRequest.getField(kept, 9), undefined);
  assert.deepEqual(GreetRequest.getField(kept, 70), Uint8Array.of(70));
  assert.deepEqual(GreetRequest.getField(new GreetRequestRef(bytes), 5), Uint8Array.of(55));
  assert.equal(GreetRequest.getField(kept, 1), 'Ada');
  for (const tag of [3, 5, 70]) {
    assert.ok(GreetRequest.clearField(kept, tag));
  }
  assert.deepEqual(kept, { name: 'Ada' });
});
