import assert from 'node:assert/strict';
import { test } from 'node:test';
import { GreetRequest } from '../src/services.js';
import { Point } from '../src/structs/nested.js';

test('the fields of a struct are got and set by name', () => {
  const point = { x: 1, y: 2 };
  assert.deepEqual(
    Point.fields.map((field) => field.name),
    ['x', 'y'],
  );
  Point.setField(point, 'y', 7);
  assert.equal(Point.getField(point, 'y'), 7);
});

test('the fields of a message are got, set and removed by tag, known or not', () => {
  const request = { name: 'Ada' };
  GreetRequest.setField(request, 9, Uint8Array.of(9));
  const decoded = GreetRequest.decode(GreetRequest.encode(request));
  assert.equal(GreetRequest.getField(decoded, 1), 'Ada');
  assert.deepEqual(GreetRequest.getField(decoded, 9), Uint8Array.of(9));
  assert.ok(GreetRequest.clearField(decoded, 9));
  assert.deepEqual(decoded, { name: 'Ada' });
});
