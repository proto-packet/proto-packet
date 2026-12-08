import assert from 'node:assert/strict';
import { test } from 'node:test';
import { IntegerFields, ListFields, TimeFields } from '../src/structs/fields.js';
import { MapFields } from '../src/structs/maps.js';
import { Point, StructFields } from '../src/structs/nested.js';
import { SetFields } from '../src/structs/sets.js';
import { checkOneEncoding, throwsReason } from './support.js';

test('a struct is a plain object of native values', () => {
  /** @type {import('../src/structs/nested.js').StructFields} */
  const value = {
    one: { x: 1, y: 2 },
    two: undefined,
    three: { one: '00000000-0000-0000-0000-000000000000', two: 'x' },
    four: { one: 'ffffffff-ffff-ffff-ffff-ffffffffffff', two: '' },
  };
  const bytes = StructFields.encode(value);
  assert.deepEqual(StructFields.decode(bytes), value);
  assert.deepEqual(StructFields.fromJson(StructFields.toJson(value)), value);
  assert.deepEqual(Point.fromJson('[1,2]'), { x: 1, y: 2 });
  checkOneEncoding(StructFields, bytes);
});

test('integers of 64 bits & more are bigints, & times are numbers & bigints', () => {
  /** @type {import('../src/structs/fields.js').IntegerFields} */
  const value = { one: 1, two: 2, three: 3, four: 4n, five: 5n, six: -6, seven: -7, eight: -8, nine: -9n, ten: -10n };
  assert.deepEqual(IntegerFields.decode(IntegerFields.encode(value)), value);
  assert.match(IntegerFields.toJson(value), /"four":"4","five":"5"/);
  throwsReason(() => IntegerFields.encode({ ...value, four: -1n }), 'InvalidValue');
  /** @type {import('../src/structs/fields.js').TimeFields} */
  const times = { one: 1n, two: 2n, three: 3n, four: 19723, five: -5n };
  assert.equal(TimeFields.toJson(times), '{"one":"1","two":"2","three":"3","four":"2024-01-01","five":"-5"}');
});

test('lists of u8 are Uint8Arrays, & sets & maps are in order', () => {
  /** @type {import('../src/structs/fields.js').ListFields} */
  const lists = {
    one: Uint8Array.of(1, 2, 3),
    two: Uint8Array.of(),
    three: new Map([
      ['b', 2],
      ['a', 1],
    ]),
  };
  assert.deepEqual([...ListFields.decode(ListFields.encode(lists)).three.keys()], ['a', 'b']);
  /** @type {import('../src/structs/sets.js').SetFields} */
  const sets = {
    one: new Set([3, 1]),
    two: new Set(),
    three: new Set(),
    four: new Set(),
    five: new Set(),
    six: new Set(['00000000-0000-0000-0000-000000000001']),
    seven: new Set(),
    eight: new Set([true]),
  };
  assert.deepEqual([...SetFields.decode(SetFields.encode(sets)).one], [1, 3]);
  throwsReason(() => SetFields.fromJson(SetFields.toJson(sets).replace('[1,3]', '[3,3]')), 'InvalidJson');
  /** @type {import('../src/structs/maps.js').MapFields} */
  const maps = {
    one: new Map([[2, 20n]]),
    two: new Map(),
    three: new Map(),
    four: new Map([[Uint8Array.of(1), ['a']]]),
    five: new Map(),
    six: undefined,
    seven: new Map(),
  };
  assert.ok(MapFields.equals(MapFields.fromJson(MapFields.toJson(maps)), maps));
});
