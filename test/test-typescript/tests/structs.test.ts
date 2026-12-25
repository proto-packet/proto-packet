import assert from 'node:assert/strict';
import { test } from 'node:test';
import { ArrayFields } from '../src/structs/arrays.ts';
import { BitsetFields } from '../src/structs/bitsets.ts';
import { Empty } from '../src/structs/empty.ts';
import { FloatFields, GeneralFields, IntegerFields, ListFields, TimeFields } from '../src/structs/fields.ts';
import { MapFields } from '../src/structs/maps.ts';
import { Point, StructFields } from '../src/structs/nested.ts';
import { GeneralFields as OptionalFields } from '../src/structs/optional_fields.ts';
import { OptionalValues } from '../src/structs/optional_values.ts';
import { SetFields } from '../src/structs/sets.ts';
import { checkOneEncoding, hex, throwsReason } from './support.ts';

test('general fields are native values', (): void => {
  const value: GeneralFields = { one: true, two: '00112233-4455-6677-8899-aabbccddeeff', three: '€', four: 'hi' };
  const bytes: Uint8Array = GeneralFields.encode(value);
  assert.deepEqual(GeneralFields.decode(bytes), value);
  assert.equal(
    GeneralFields.toJson(value),
    '{"one":true,"two":"00112233-4455-6677-8899-aabbccddeeff","three":"€","four":"hi"}',
  );
  assert.deepEqual(
    GeneralFields.fromJson('{"four":"hi","three":"€","two":"{00112233-4455-6677-8899-AABBCCDDEEFF}","one":true}'),
    value,
  );
  checkOneEncoding(GeneralFields, bytes);
  throwsReason(() => GeneralFields.encode({ ...value, four: '\ud800' }), 'InvalidValue');
  throwsReason(() => GeneralFields.encode({ ...value, four: 'x'.repeat(40) + '\udc00' }), 'InvalidValue');
  throwsReason(() => GeneralFields.encode({ ...value, three: '\udc00' }), 'InvalidValue');
  throwsReason(() => GeneralFields.encode({ ...value, three: 'ab' }), 'InvalidValue');
  throwsReason(() => GeneralFields.toJson({ ...value, four: '\ud800' }), 'InvalidValue');
  throwsReason(() => GeneralFields.encode({ ...value, two: '00112233-4455-6677-8899-AABBCCDDEEFF' }), 'InvalidValue');
});

test('integers of 64 bits & more are bigints, written as JSON strings', (): void => {
  const value: IntegerFields = {
    one: 255,
    two: 65535,
    three: 4294967295,
    four: 18446744073709551615n,
    five: 340282366920938463463374607431768211455n,
    six: -128,
    seven: -32768,
    eight: -2147483648,
    nine: -9223372036854775808n,
    ten: -170141183460469231731687303715884105728n,
  };
  const bytes: Uint8Array = IntegerFields.encode(value);
  assert.deepEqual(IntegerFields.decode(bytes), value);
  const json: string = IntegerFields.toJson(value);
  assert.match(json, /"four":"18446744073709551615"/);
  assert.deepEqual(IntegerFields.fromJson(json), value);
  checkOneEncoding(IntegerFields, bytes);
});

test('integers out of their range are rejected', (): void => {
  const value: IntegerFields = {
    one: 256,
    two: 0,
    three: 0,
    four: 0n,
    five: 0n,
    six: 0,
    seven: 0,
    eight: 0,
    nine: 0n,
    ten: 0n,
  };
  throwsReason(() => IntegerFields.encode(value), 'InvalidValue');
  throwsReason(() => IntegerFields.encode({ ...value, one: 1.5 }), 'InvalidValue');
  throwsReason(() => IntegerFields.encode({ ...value, one: 0, four: -1n }), 'InvalidValue');
  throwsReason(
    () => IntegerFields.fromJson(IntegerFields.toJson({ ...value, one: 0 }).replace('"one":0', '"one":-0')),
    'InvalidJson',
  );
});

test('an f32 is rounded, & NaN & -0 have one encoding', (): void => {
  const value: FloatFields = { one: 0.1, two: -0 };
  const decoded: FloatFields = FloatFields.decode(FloatFields.encode(value));
  assert.equal(decoded.one, Math.fround(0.1));
  assert.ok(Object.is(decoded.two, 0));
  assert.equal(FloatFields.toJson(value), '{"one":0.1,"two":0.0}');
  assert.equal(FloatFields.toJson({ one: NaN, two: -Infinity }), '{"one":"NaN","two":"-Infinity"}');
  assert.equal(FloatFields.toJson({ one: 1e7, two: 1e16 }), '{"one":10000000.0,"two":1e+16}');
  const nan: Uint8Array = FloatFields.encode({ one: NaN, two: NaN });
  assert.equal(hex(nan), '0000c07f000000000000f87f');
  throwsReason(() => FloatFields.decode(Uint8Array.of(1, 0, 0xc0, 0x7f, 0, 0, 0, 0, 0, 0, 0xf8, 0x7f)), 'InvalidFloat');
  throwsReason(() => FloatFields.decode(Uint8Array.of(0, 0, 0, 0x80, 0, 0, 0, 0, 0, 0, 0, 0)), 'InvalidFloat');
});

test('times are numbers of days & nanoseconds, & bigints of their units', (): void => {
  const value: TimeFields = { one: -1n, two: 2n, three: 1700000000000n, four: -719528, five: 5n };
  const bytes: Uint8Array = TimeFields.encode(value);
  assert.deepEqual(TimeFields.decode(bytes), value);
  assert.equal(
    TimeFields.toJson(value),
    '{"one":"-1","two":"2","three":"1700000000000","four":"0000-01-01","five":"5"}',
  );
  assert.deepEqual(TimeFields.fromJson(TimeFields.toJson(value)), value);
});

test('lists of u8 are Uint8Arrays & maps are Maps', (): void => {
  const value: ListFields = {
    one: Uint8Array.of(1, 2, 3),
    two: Uint8Array.of(4),
    three: new Map([
      ['b', 2],
      ['a', 1],
    ]),
  };
  const bytes: Uint8Array = ListFields.encode(value);
  const decoded: ListFields = ListFields.decode(bytes);
  assert.deepEqual(decoded, { ...value, three: new Map([...value.three].sort()) });
  assert.deepEqual([...decoded.three.keys()], ['a', 'b']);
  assert.equal(ListFields.toJson(value), '{"one":"AQID","two":"BA==","three":{"a":1,"b":2}}');
  throwsReason(() => ListFields.encode({ ...value, one: Uint8Array.of(1, 2) }), 'InvalidValue');
});

test('nested & optional struct fields', (): void => {
  const value: StructFields = {
    one: { x: 1, y: 2 },
    two: undefined,
    three: { one: '00000000-0000-0000-0000-000000000000', two: 'x' },
    four: { one: 'ffffffff-ffff-ffff-ffff-ffffffffffff', two: '' },
  };
  const bytes: Uint8Array = StructFields.encode(value);
  assert.deepEqual(StructFields.decode(bytes), value);
  assert.ok(StructFields.equals(StructFields.decode(bytes), { ...value, two: undefined }));
  assert.match(StructFields.toJson(value), /^\{"one":\{"x":1,"y":2\},"three":/);
  assert.deepEqual(StructFields.fromJson(StructFields.toJson(value)), value);
  checkOneEncoding(StructFields, bytes);
});

test('a struct reads its JSON as an object or as an array of its fields', (): void => {
  assert.deepEqual(Point.fromJson('[1,2]'), { x: 1, y: 2 });
  assert.deepEqual(Point.fromJson('{"y":2,"x":1,"z":3}'), { x: 1, y: 2 });
  assert.throws(() => Point.fromJson('{"x":1}'), /missing field `y`/);
  assert.throws(() => Point.fromJson('{"x":1,"x":1,"y":2}'), /duplicate field `x`/);
  assert.deepEqual(Empty.fromJson('{}'), {});
  assert.equal(hex(Empty.encode({})), '');
});

test('an option of an option is in an array, & a field of one is null when present & empty', (): void => {
  const value: OptionalValues = {
    one: [1, null],
    two: ['a', null, ''],
    three: new Map([
      [null, 'x'],
      [1, null],
    ]),
    four: null,
    five: undefined,
    six: [null, 'Red', 7],
    seven: [null, { case: 'Circle', value: 1 }],
    eight: [true, null],
  };
  const bytes: Uint8Array = OptionalValues.encode(value);
  assert.deepEqual(OptionalValues.decode(bytes), value);
  const json: string = OptionalValues.toJson(value);
  assert.match(json, /"three":\[\[null,"x"\],\[1,null\]\],"four":null,"six"/);
  assert.deepEqual(OptionalValues.fromJson(json), value);
  checkOneEncoding(OptionalValues, bytes);
});

test('arrays have their lengths, & arrays of bool are bits', (): void => {
  const value: ArrayFields = {
    one: [1, 2, 3],
    two: [true, false],
    three: [
      { x: 1, y: 2 },
      { x: 3, y: 4 },
    ],
    four: [Uint8Array.of(1, 2, 3), Uint8Array.of(4, 5, 6)],
    five: undefined,
    six: [[1, 2]],
    seven: ['a', 'b'],
    eight: [Uint8Array.of(), Uint8Array.of(9)],
  };
  const bytes: Uint8Array = ArrayFields.encode(value);
  assert.deepEqual(ArrayFields.decode(bytes), value);
  throwsReason(() => ArrayFields.encode({ ...value, two: [true] }), 'InvalidValue');
  throwsReason(() => ArrayFields.fromJson(ArrayFields.toJson(value).replace('[true,false]', '[true]')), 'InvalidJson');
  checkOneEncoding(ArrayFields, bytes);
});

test('a bitset ends with a marker bit', (): void => {
  const value: BitsetFields = {
    one: [true, false, true],
    two: [],
    three: [[], [true]],
    four: new Map([[[false], [true]]]),
  };
  const bytes: Uint8Array = BitsetFields.encode(value);
  assert.deepEqual(BitsetFields.decode(bytes), value);
  assert.equal(
    BitsetFields.toJson(value),
    '{"one":[true,false,true],"two":[],"three":[[],[true]],"four":[[[false],[true]]]}',
  );
  checkOneEncoding(BitsetFields, bytes);
});

test('a set is written in order, & rejects equal elements', (): void => {
  const value: SetFields = {
    one: new Set([3, 1, 2]),
    two: new Set(['b', 'a']),
    three: new Set([
      { x: 2, y: 0 },
      { x: 1, y: 5 },
    ]),
    four: new Set([Uint8Array.of(2), Uint8Array.of(1, 0)]),
    five: new Set([new Set([2]), new Set([1, 3])]),
    six: undefined,
    seven: new Set([{}]),
    eight: new Set([true, false]),
  };
  const decoded: SetFields = SetFields.decode(SetFields.encode(value));
  assert.deepEqual([...decoded.one], [1, 2, 3]);
  assert.deepEqual(
    [...decoded.three],
    [
      { x: 1, y: 5 },
      { x: 2, y: 0 },
    ],
  );
  assert.ok(SetFields.equals(decoded, value));
  throwsReason(() => SetFields.encode({ ...value, seven: new Set([{}, {}]) }), 'InvalidSet');
  throwsReason(
    () => SetFields.fromJson(SetFields.toJson(value).replace('"one":[1,2,3]', '"one":[1,1]')),
    'InvalidJson',
  );
  checkOneEncoding(SetFields, SetFields.encode(value));
});

test('a map is written in the order of its keys, & keys that are not text are pairs', (): void => {
  const value: MapFields = {
    one: new Map([
      [2, 20n],
      [1, 10n],
    ]),
    two: new Map([['k', 'v']]),
    three: new Map([
      [
        { x: 1, y: 1 },
        { one: '00000000-0000-0000-0000-000000000001', two: 's' },
      ],
    ]),
    four: new Map([[Uint8Array.of(1), ['a']]]),
    five: new Map([[1, new Map([[2, true]])]]),
    six: new Map([['00000000-0000-0000-0000-00000000000a', [1.5, -2]]]),
    seven: new Map([[7, {}]]),
  };
  const json: string = MapFields.toJson(value);
  assert.match(json, /^\{"one":\{"1":"10","2":"20"\},"two":\{"k":"v"\},"three":\[\[\{"x":1,"y":1\},/);
  assert.ok(MapFields.equals(MapFields.fromJson(json), value));
  const bytes: Uint8Array = MapFields.encode(value);
  assert.ok(MapFields.equals(MapFields.decode(bytes), value));
  throwsReason(() => MapFields.fromJson(json.replace('"1":"10","2":"20"', '"1":"10","1":"20"')), 'InvalidJson');
  checkOneEncoding(MapFields, bytes);
});

test('invalid bytes fail with their reason', (): void => {
  throwsReason(() => Point.decode(Uint8Array.of(1, 2, 3)), 'TooShort');
  throwsReason(() => Point.decode(new Uint8Array(9)), 'TooLong');
  throwsReason(() => GeneralFields.decode(new Uint8Array(4)), 'TooShort');
  const general: Uint8Array = GeneralFields.encode({
    one: false,
    two: '00000000-0000-0000-0000-000000000000',
    three: 'a',
    four: '',
  });
  const badChar: Uint8Array = general.slice();
  badChar.set([0x00, 0xd8, 0, 0], 16);
  throwsReason(() => GeneralFields.decode(badChar), 'InvalidChar');
  const badBits: Uint8Array = general.slice();
  badBits[20] = 2;
  throwsReason(() => GeneralFields.decode(badBits), 'InvalidBitPadding');
});

test('an encoding has nothing of the ones before it, or of one in a getter', (): void => {
  const point: Point = { x: 1, y: 2 };
  const encoded: Uint8Array = Point.encode(point);
  const larger: GeneralFields = {
    one: true,
    two: 'ffffffff-ffff-ffff-ffff-ffffffffffff',
    three: '\u{10ffff}',
    four: 'x'.repeat(100),
  };
  for (const length of [100, 2_000, 60_000, 200_000, 100]) {
    const text: string = '\uffff'.repeat(length);
    assert.equal(GeneralFields.decode(GeneralFields.encode({ ...larger, four: text })).four, text);
    assert.equal(hex(Point.encode(point)), '0100000002000000');
    assert.equal(hex(OptionalFields.encode({})), '00'.repeat(21));
  }

  // a value that fails after its first field
  throwsReason(() => Point.encode({ x: 0xffff_ffff, y: 0.5 }), 'InvalidValue');
  assert.equal(hex(Point.encode({ x: 0, y: 0 })), '0000000000000000');

  // a value whose field encodes another one
  const nested: Point = {
    get x(): number {
      return Point.encode({ x: 0xffff_ffff, y: 0xffff_ffff }).length;
    },
    y: 0,
  };
  assert.equal(hex(Point.encode(nested)), '0800000000000000');
  assert.equal(hex(encoded), '0100000002000000');
});
