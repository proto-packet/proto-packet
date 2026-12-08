import assert from 'node:assert/strict';
import { test } from 'node:test';
import { TimeFields as OptionalTimeFields } from '../src/messages/optional_fields.ts';
import { TimeFields } from '../src/structs/fields.ts';
import { Hours, TimeOfDayCase, TimeOfDayFields, TimeOfDayMessage } from '../src/time_of_day.ts';
import { checkOneEncoding, hex, throwsReason } from './support.ts';

test('a date is a number of days since 1970-01-01, written as text', (): void => {
  const value: TimeFields = { one: 0n, two: 0n, three: 0n, four: 0, five: 0n };
  assert.match(TimeFields.toJson(value), /"four":"1970-01-01"/);
  assert.match(TimeFields.toJson({ ...value, four: 19723 }), /"four":"2024-01-01"/);
  assert.match(TimeFields.toJson({ ...value, four: -1 }), /"four":"1969-12-31"/);
  assert.match(TimeFields.toJson({ ...value, four: 2932896 }), /"four":"9999-12-31"/);
  assert.equal(TimeFields.fromJson(TimeFields.toJson({ ...value, four: 11016 })).four, 11016);
  assert.match(TimeFields.toJson({ ...value, four: 2932897 }), /"four":"\+10000-01-01"/);
  assert.match(TimeFields.toJson({ ...value, four: -719529 }), /"four":"-0001-12-31"/);
  assert.equal(TimeFields.fromJson(TimeFields.toJson({ ...value, four: -(2 ** 31) })).four, -(2 ** 31));
  throwsReason(() => TimeFields.encode({ ...value, four: 2 ** 31 }), 'InvalidValue');
  throwsReason(() => TimeFields.encode({ ...value, four: 0.5 }), 'InvalidValue');
  throwsReason(() => TimeFields.fromJson(TimeFields.toJson(value).replace('1970-01-01', '1970-02-30')), 'InvalidJson');
});

test('times are signed numbers of their units', (): void => {
  const value: OptionalTimeFields = { one: -(2n ** 63n), three: 2n ** 63n - 1n, five: null };
  assert.deepEqual(OptionalTimeFields.decode(OptionalTimeFields.encode(value)), value);
  assert.equal(
    OptionalTimeFields.toJson(value),
    '{"one":"-9223372036854775808","three":"9223372036854775807","five":null}',
  );
  throwsReason(() => OptionalTimeFields.encode({ one: 2n ** 63n }), 'InvalidValue');
});

test('a time of day is nanoseconds since midnight, written as text', (): void => {
  const hours: Hours = { opens: 9 * 3600e9, closes: 17.5 * 3600e9 };
  assert.equal(Hours.toJson(hours), '{"opens":"09:00:00","closes":"17:30:00"}');
  assert.deepEqual(Hours.fromJson('{"opens":"09:00:00","closes":"17:30:00"}'), hours);
  const value: TimeOfDayFields = {
    one: 1,
    two: undefined,
    three: [86399999999999, 1000],
    four: [0, 1e6],
    five: [hours],
  };
  const bytes: Uint8Array = TimeOfDayFields.encode(value);
  assert.deepEqual(TimeOfDayFields.decode(bytes), value);
  assert.match(
    TimeOfDayFields.toJson(value),
    /"one":"00:00:00.000000001","three":\["23:59:59.999999999","00:00:00.000001"\],"four":\["00:00:00","00:00:00.001"\]/,
  );
  assert.deepEqual(TimeOfDayFields.fromJson(TimeOfDayFields.toJson(value)), value);
  assert.equal(hex(TimeOfDayMessage.encode({ one: 0 })).length > 0, true);
  assert.deepEqual(TimeOfDayCase.decode(TimeOfDayCase.encode({ case: 'One', value: 5 })), { case: 'One', value: 5 });
  checkOneEncoding(TimeOfDayFields, bytes);
  throwsReason(() => Hours.encode({ opens: 86400e9, closes: 0 }), 'InvalidValue');
  throwsReason(
    () => Hours.decode(Uint8Array.of(0, 0, 0x4f, 0x91, 0x94, 0x4e, 0, 0, ...new Uint8Array(8))),
    'InvalidTimeOfDay',
  );
  throwsReason(() => Hours.fromJson('{"opens":"24:00:00","closes":"00:00:00"}'), 'InvalidJson');
});
