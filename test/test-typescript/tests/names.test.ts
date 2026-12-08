import assert from 'node:assert/strict';
import { test } from 'node:test';
import { Labeled, Map_, Tone, Value, Vec3 } from '../renames/renames.ts';
import { FunctionNames as MessageFunctionNames } from '../src/messages/names.ts';
import { FormNames } from '../src/enums/cases.ts';
import { ClearNames, FunctionNames, KeywordNames } from '../src/structs/names.ts';

test('fields are in camel case & keep their schema names in JSON', (): void => {
  const value: ClearNames = { name: 1, clearName: 2 };
  assert.equal(ClearNames.toJson(value), '{"name":1,"clear_name":2}');
  assert.deepEqual(ClearNames.fromJson('{"name":1,"clear_name":2}'), value);
  assert.throws(() => ClearNames.fromJson('{"name":1,"clearName":2}'), /missing field `clear_name`/);
});

test('fields named like keywords & functions are plain properties', (): void => {
  const value: FunctionNames = { new: 1, decode: 2, asBytes: 3, min: 4, into: 5 };
  assert.deepEqual(FunctionNames.decode(FunctionNames.encode(value)), value);
  assert.deepEqual(KeywordNames.fromJson('{"option":1}'), { option: 1 });
  const message: MessageFunctionNames = { default: 1, unknownFields: 2, encodeToVec: 3 };
  assert.deepEqual(MessageFunctionNames.decode(MessageFunctionNames.encode(message)), message);
  assert.equal(FormNames.toJson('Ref'), '"Ref"');
});

test('names that clash with the members of every object end with `_`', (): void => {
  const value: Map_ = { toString_: 1, constructor_: 2 };
  assert.deepEqual(Map_.decode(Map_.encode(value)), value);
  assert.equal(Map_.toJson(value), '{"to_string":1,"constructor":2}');
  assert.deepEqual(Map_.fromJson('{"to_string":1,"constructor":2}'), value);
  assert.equal(Object.getPrototypeOf(Map_.fromJson('{"to_string":1,"constructor":2}')), Object.prototype);
});

test('renamed types, fields & cases keep their schema names in JSON', (): void => {
  const coords: Vec3 = { first: 1, setY: 2 };
  assert.equal(Vec3.toJson(coords), '{"x":1,"set_y":2}');
  const labeled: Labeled = { pageTitle: 't', coords, map: { toString_: 0, constructor_: 0 } };
  assert.deepEqual(Labeled.decode(Labeled.encode(labeled)), labeled);
  assert.equal(
    Labeled.toJson(labeled),
    '{"name":"t","coords":{"x":1,"set_y":2},"map":{"to_string":0,"constructor":0}}',
  );
  assert.equal(Tone.toJson('Deep'), '"Dark"');
  assert.equal(Tone.fromJson('"Dark"'), 'Deep');
  assert.equal(Tone.decode(Uint8Array.of(2, 0)), 'Deep');
  assert.equal(Tone.tag('Deep'), 2);
  const int: Value = { case: 'Int', value: 7 };
  assert.equal(Value.toJson(int), '{"Number":7}');
  assert.deepEqual(Value.fromJson('{"Number":7}'), int);
  assert.deepEqual(Value.decode(Value.encode({ case: 'Shade', value: 'Deep' })), { case: 'Shade', value: 'Deep' });
  assert.throws(() => Value.fromJson('{"Int":7}'), /an unknown case "Int"/);
});
