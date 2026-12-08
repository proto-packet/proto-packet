import assert from 'node:assert/strict';
import { test } from 'node:test';
import { GeneralCases, IntegerCases, ListCases } from '../src/variants/cases.ts';
import { Signal, Value } from '../src/variants/empty_cases.ts';
import { IntegerCases as OptionalIntegerCases } from '../src/variants/optional_cases.ts';
import { Empty, Shape } from '../src/variants/shapes.ts';
import { checkOneEncoding, hex, throwsReason } from './support.ts';

test('a case is its name & its value', (): void => {
  const value: GeneralCases = { case: 'Four', value: 'hi' };
  const bytes: Uint8Array = GeneralCases.encode(value);
  assert.equal(hex(bytes), '04006869');
  assert.deepEqual(GeneralCases.decode(bytes), value);
  assert.equal(GeneralCases.toJson(value), '{"Four":"hi"}');
  assert.deepEqual(GeneralCases.fromJson('{"Four":"hi"}'), value);
  assert.deepEqual(GeneralCases.fromJson('{"4":"aGk="}'), value);
  assert.deepEqual(IntegerCases.fromJson('{"Five":"7"}'), { case: 'Five', value: 7n });
  assert.deepEqual(ListCases.decode(ListCases.encode({ case: 'Four', value: new Set(['b', 'a']) })), {
    case: 'Four',
    value: new Set(['a', 'b']),
  });
  checkOneEncoding(GeneralCases, bytes);
});

test('an empty case is only its name', (): void => {
  assert.equal(Value.toJson({ case: 'None' }), '"None"');
  assert.deepEqual(Value.fromJson('"None"'), { case: 'None' });
  assert.deepEqual(Value.fromJson('{"None":null}'), { case: 'None' });
  assert.deepEqual(Value.fromJson('{"1":""}'), { case: 'None' });
  assert.equal(hex(Signal.encode({ case: 'Stop' })), '0200');
  throwsReason(() => Value.fromJson('"Number"'), 'InvalidJson');
  throwsReason(() => Value.fromJson('{"None":1}'), 'InvalidJson');
  throwsReason(() => Value.decode(Uint8Array.of(1, 0, 0)), 'TooLong');
});

test('an unknown case is kept & written back', (): void => {
  const bytes: Uint8Array = Uint8Array.of(9, 0, 1, 2);
  const value: Shape = Shape.decode(bytes);
  assert.deepEqual(value, { case: null, tag: 9, bytes: Uint8Array.of(1, 2) });
  assert.equal(hex(Shape.encode(value)), '09000102');
  assert.equal(Shape.toJson(value), '{"9":"AQI="}');
  assert.deepEqual(Shape.fromJson('{"9":"AQI="}'), value);
  assert.deepEqual(Empty.decode(bytes), value);
  throwsReason(() => Shape.encode({ case: null, tag: 1, bytes: new Uint8Array() }), 'InvalidValue');
});

test('an optional case value is null when empty', (): void => {
  const value: OptionalIntegerCases = { case: 'Four', value: null };
  const bytes: Uint8Array = OptionalIntegerCases.encode(value);
  assert.equal(hex(bytes), '0400000000000000000000');
  assert.deepEqual(OptionalIntegerCases.decode(bytes), value);
  assert.equal(OptionalIntegerCases.toJson(value), '{"Four":null}');
  assert.deepEqual(OptionalIntegerCases.fromJson('{"Four":null}'), value);
  checkOneEncoding(OptionalIntegerCases, bytes);
});

test('invalid variants fail with their reason', (): void => {
  throwsReason(() => GeneralCases.decode(Uint8Array.of(1)), 'TooShort');
  throwsReason(() => GeneralCases.decode(Uint8Array.of(0, 0)), 'InvalidVariant');
  throwsReason(() => GeneralCases.decode(Uint8Array.of(1, 0, 2)), 'InvalidBool');
  throwsReason(() => GeneralCases.fromJson('{}'), 'InvalidJson');
  throwsReason(() => GeneralCases.fromJson('{"One":true,"Two":"x"}'), 'InvalidJson');
  throwsReason(() => GeneralCases.fromJson('{"Five":1}'), 'InvalidJson');
});
