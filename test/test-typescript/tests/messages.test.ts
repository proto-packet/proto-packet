import assert from 'node:assert/strict';
import { test } from 'node:test';
import { Aliases } from '../src/imports.ts';
import { Collections } from '../src/messages/collections.ts';
import { Empty } from '../src/messages/empty.ts';
import { GeneralFields } from '../src/messages/fields.ts';
import { NamedFields } from '../src/messages/nested.ts';
import { IntegerFields } from '../src/messages/optional_fields.ts';
import { EdgeTags, UnorderedTags } from '../src/messages/tags.ts';
import { VersionOne, VersionTwo } from '../src/messages/versions.ts';
import { checkOneEncoding, hex, throwsReason } from './support.ts';

test('a message has only its present fields', (): void => {
  const value: GeneralFields = { two: '00000000-0000-0000-0000-000000000002', four: 'x' };
  const bytes: Uint8Array = GeneralFields.encode(value);
  assert.deepEqual(GeneralFields.decode(bytes), value);
  assert.equal(GeneralFields.toJson(value), '{"two":"00000000-0000-0000-0000-000000000002","four":"x"}');
  assert.deepEqual(
    GeneralFields.fromJson('{"one":null,"two":"00000000-0000-0000-0000-000000000002","four":"x"}'),
    value,
  );
  assert.equal(hex(Empty.encode({})), '');
  assert.deepEqual(GeneralFields.decode(new Uint8Array()), {});
  checkOneEncoding(GeneralFields, bytes);
});

test('a field of an option is null when present & empty', (): void => {
  const value: IntegerFields = { one: null, four: 4n };
  const bytes: Uint8Array = IntegerFields.encode(value);
  assert.deepEqual(IntegerFields.decode(bytes), value);
  assert.equal(IntegerFields.toJson(value), '{"one":null,"four":"4"}');
  assert.deepEqual(IntegerFields.fromJson('{"one":null,"four":"4"}'), value);
});

test('the unknown fields of a newer version are kept & written back', (): void => {
  const two: VersionTwo = { isNew: true, id: 7, score: 1.5, name: 'n', notes: ['a'] };
  const bytes: Uint8Array = VersionTwo.encode(two);
  const one: VersionOne = VersionOne.decode(bytes);
  assert.equal(one.id, 7);
  assert.equal(one.name, 'n');
  assert.deepEqual(
    one.$unknown?.map((field) => field.tag),
    [1, 3, 5],
  );
  assert.equal(hex(VersionOne.encode(one)), hex(bytes));
  const json: string = VersionOne.toJson(one);
  assert.equal(json, '{"id":7,"name":"n","1":"AQ==","3":"AADAPw==","5":"AQAAAGE="}');
  assert.equal(hex(VersionOne.encode(VersionOne.fromJson(json))), hex(bytes));
  assert.deepEqual(VersionTwo.decode(VersionOne.encode(one)), two);
});

test('unknown fields are checked & read by their tags in JSON', (): void => {
  throwsReason(() => VersionOne.encode({ $unknown: [{ tag: 2, bytes: new Uint8Array() }] }), 'InvalidValue');
  throwsReason(() => VersionOne.encode({ $unknown: [{ tag: 0, bytes: new Uint8Array() }] }), 'InvalidValue');
  const sorted: VersionOne = {
    $unknown: [
      { tag: 9, bytes: Uint8Array.of(9) },
      { tag: 1, bytes: Uint8Array.of(1) },
    ],
  };
  assert.equal(VersionOne.toJson(sorted), '{"1":"AQ==","9":"CQ=="}');
  assert.deepEqual(VersionOne.fromJson('{"2":"BwAAAA==","x":1,"01":2}'), { id: 7 });
  throwsReason(() => VersionOne.fromJson('{"9":"AQ==","9":"AQ=="}'), 'InvalidJson');
  throwsReason(() => VersionOne.fromJson('{"2":"AQ=="}'), 'TooShort');
});

test('tags from 1 to 65535 & tags declared out of order', (): void => {
  const edges: EdgeTags = { min: 1, max: 2 };
  const bytes: Uint8Array = EdgeTags.encode(edges);
  assert.deepEqual(EdgeTags.decode(bytes), edges);
  assert.equal(hex(bytes).slice(0, 4), '0100');
  checkOneEncoding(EdgeTags, bytes);
  const unordered: UnorderedTags = { three: 'c', one: 'a', two: 'b' };
  assert.equal(UnorderedTags.toJson(unordered), '{"three":"c","one":"a","two":"b"}');
  assert.deepEqual(Object.keys(UnorderedTags.decode(UnorderedTags.encode(unordered))), ['one', 'two', 'three']);
});

test('a message is ordered by its bytes', (): void => {
  assert.ok(GeneralFields.compare({ four: 'a' }, { four: 'b' }) < 0);
  assert.ok(GeneralFields.equals({ four: 'a', three: undefined }, { four: 'a' }));
  assert.ok(GeneralFields.compare({}, { one: false }) < 0);
});

test('collections & nested messages', (): void => {
  const value: Collections = {
    one: [1],
    three: [{ key: 'k', value: 1 }, {}],
    five: [true, false, false, false, false, false, false, false, false, true],
    seven: new Map([['z', 1]]),
    eight: new Map([[{ key: 'b' }, { value: 2 }]]),
    nine: [{}, { key: 'x' }],
    ten: new Set([{ value: 2 }, { value: 1 }]),
  };
  const bytes: Uint8Array = Collections.encode(value);
  assert.ok(Collections.equals(Collections.decode(bytes), value));
  assert.ok(Collections.equals(Collections.fromJson(Collections.toJson(value)), value));
  checkOneEncoding(Collections, bytes);
  const named: NamedFields = { three: { text: 't' }, five: { five: { one: { x: 1, y: 2 } } } };
  assert.deepEqual(NamedFields.decode(NamedFields.encode(named)), named);
});

test('imported types with aliases', (): void => {
  const value: Aliases = { emptyStruct: {}, emptyMessage: {}, point: { x: 1, y: 2 }, boxingPoint: { x: -1, y: 1 } };
  assert.deepEqual(Aliases.decode(Aliases.encode(value)), value);
  assert.equal(
    Aliases.toJson(value),
    '{"empty_struct":{},"empty_message":{},"point":{"x":1,"y":2},"boxing_point":{"x":-1,"y":1}}',
  );
});

test('invalid messages fail with their reason', (): void => {
  throwsReason(() => GeneralFields.decode(new Uint8Array(9)), 'TooShort');
  throwsReason(() => GeneralFields.decode(new Uint8Array(10)), 'InvalidMessage');
  const impossibleHigh: Uint8Array = Uint8Array.of(0xff, 0xff, 0, 0, 0, 0, 0, 0, 0, 0);
  throwsReason(() => VersionOne.decode(impossibleHigh), 'InvalidMessage');
  const high: Uint8Array = Uint8Array.of(2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 70, 0, 70, 0, 4, 0, 0, 0);
  throwsReason(() => VersionOne.decode(high), 'InvalidMessage');
  const ends: Uint8Array = Uint8Array.of(0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 9, 0, 0, 0);
  throwsReason(() => VersionOne.decode(ends), 'InvalidEnd');
  throwsReason(() => GeneralFields.fromJson('[]'), 'InvalidJson');
  // duplicate optional fields are rejected even when null or mixed with tag keys
  throwsReason(() => VersionOne.fromJson('{"id":1,"id":null}'), 'InvalidJson');
  throwsReason(() => VersionOne.fromJson('{"id":null,"id":1}'), 'InvalidJson');
  throwsReason(() => VersionOne.fromJson('{"id":null,"id":null}'), 'InvalidJson');
  throwsReason(() => VersionOne.fromJson('{"id":null,"2":"BwAAAA=="}'), 'InvalidJson');
  throwsReason(() => VersionOne.fromJson('{"2":"BwAAAA==","id":null}'), 'InvalidJson');
  // leading plus is rejected in quoted 64-bit and 128-bit integers
  throwsReason(() => IntegerFields.fromJson('{"four":"+4"}'), 'InvalidJson');
  throwsReason(() => IntegerFields.fromJson('{"five":"+5"}'), 'InvalidJson');
});
