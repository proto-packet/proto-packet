import assert from 'node:assert/strict';
import { test } from 'node:test';
import { MAX_LEVELS } from 'proto-packet';
import { Node } from '../src/boxing.js';
import { ManyCases } from '../src/enums/cases.js';
import { VersionOne, VersionTwo } from '../src/messages/versions.js';
import { Value } from '../src/variants/empty_cases.js';
import { Shape } from '../src/variants/shapes.js';
import { Labeled, Tone } from '../renames/renames.js';
import { hex, throwsReason } from './support.js';

test('a message keeps its unknown fields & writes them back', () => {
  const bytes = VersionTwo.encode({ isNew: true, id: 7, notes: ['a'] });
  const one = VersionOne.decode(bytes);
  assert.deepEqual(
    one.$unknown?.map((field) => field.tag),
    [1, 5],
  );
  assert.equal(hex(VersionOne.encode(one)), hex(bytes));
  assert.equal(VersionOne.toJson(one), '{"id":7,"1":"AQ==","5":"AQAAAGE="}');
});

test('a variant keeps its unknown cases, & an enum its unknown tags', () => {
  const unknown = Shape.decode(Uint8Array.of(9, 0, 1));
  assert.deepEqual(unknown, { case: null, tag: 9, bytes: Uint8Array.of(1) });
  assert.equal(hex(Shape.encode(unknown)), '090001');
  assert.equal(Value.toJson({ case: 'None' }), '"None"');
  assert.deepEqual(Value.fromJson('{"Number":2}'), { case: 'Number', value: 2 });
  assert.equal(ManyCases.decode(Uint8Array.of(7, 0)), 7);
  assert.equal(ManyCases.toJson(7), '7');
  throwsReason(() => ManyCases.decode(Uint8Array.of(0, 0)), 'InvalidEnum');
});

test('values nest at most 64 levels', () => {
  /** @type {import('../src/boxing.js').Node} */
  let node = { value: 0, next: undefined };
  for (let index = 1; index < MAX_LEVELS; index++) {
    node = { value: index, next: node };
  }
  assert.deepEqual(Node.decode(Node.encode(node)), node);
  throwsReason(() => Node.encode({ value: 0, next: node }), 'NestedTooDeep');
  throwsReason(() => Node.fromJson(`{"value":0,"next":${Node.toJson(node)}}`), 'NestedTooDeep');
});

test('renamed names keep their schema names in JSON', () => {
  const labeled = { pageTitle: 't', coords: { first: 1, setY: 2 }, map: { toString_: 3, constructor_: 4 } };
  assert.equal(
    Labeled.toJson(labeled),
    '{"name":"t","coords":{"x":1,"set_y":2},"map":{"to_string":3,"constructor":4}}',
  );
  assert.deepEqual(Labeled.decode(Labeled.encode(labeled)), labeled);
  assert.equal(Tone.fromJson('"Dark"'), 'Deep');
});
