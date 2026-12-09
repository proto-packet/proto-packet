import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  checkUtf8,
  compareStrings,
  dateText,
  decodeBase64,
  decodeUtf8,
  encodeBase64,
  parseDate,
  parseTimeOfDay,
  parseUuid,
  timeOfDayText,
} from '../src/text.ts';

test('base 64 has one text for every byte string', (): void => {
  for (let len: number = 0; len < 8; len++) {
    const bytes: Uint8Array = Uint8Array.from({ length: len }, (_: unknown, index: number): number => index * 37);
    const text: string = encodeBase64(bytes);
    assert.equal(text, Buffer.from(bytes).toString('base64'));
    assert.deepEqual(decodeBase64(text), bytes);
  }
  for (const text of ['A', 'AB==C', 'AQ', 'AR==', 'AQI=x', 'A===', 'AQ=A', 'AQ-_', ' AQ==']) {
    assert.equal(decodeBase64(text), undefined, text);
  }
});

test('a uuid is read in the forms of Rust, & written in lowercase with hyphens', (): void => {
  const uuid: string = '67e55044-10b1-426f-9247-bb680e5fe0c8';
  for (const text of [uuid, uuid.toUpperCase(), '67e5504410b1426f9247bb680e5fe0c8', `{${uuid}}`, `urn:uuid:${uuid}`]) {
    assert.equal(parseUuid(text), uuid, text);
  }
  for (const text of ['67e5504410b1426f9247bb680e5fe0c', '67e55044-10b1-426f-9247bb680e5fe0c8-', `(${uuid})`, '']) {
    assert.equal(parseUuid(text), undefined, text);
  }
});

test('a date is ISO 8601 text in the proleptic Gregorian calendar', (): void => {
  const dates: [number, string][] = [
    [0, '1970-01-01'],
    [-1, '1969-12-31'],
    [11016, '2000-02-29'],
    [-719528, '0000-01-01'],
    [-719529, '-0001-12-31'],
    [2932897, '+10000-01-01'],
    [2 ** 31 - 1, '+5881580-07-11'],
    [-(2 ** 31), '-5877641-06-23'],
  ];
  for (const [days, text] of dates) {
    assert.equal(dateText(days), text);
    assert.equal(parseDate(text), days, text);
  }
  for (const text of [
    '2001-02-29',
    '1970-1-01',
    '10000-01-01',
    '+0001-01-01',
    '+05881580-07-11',
    '+5881580-07-12',
    '',
  ]) {
    assert.equal(parseDate(text), undefined, text);
  }
});

test('a time of day is ISO 8601 text with no trailing zeros', (): void => {
  const times: [number, string][] = [
    [0, '00:00:00'],
    [1, '00:00:00.000000001'],
    [49_500_500_000_000, '13:45:00.5'],
    [86_399_999_999_999, '23:59:59.999999999'],
  ];
  for (const [nanos, text] of times) {
    assert.equal(timeOfDayText(nanos), text);
    assert.equal(parseTimeOfDay(text), nanos, text);
  }
  assert.equal(parseTimeOfDay('13:45:00.50'), 49_500_500_000_000);
  for (const text of ['24:00:00', '1:00:00', '00:60:00', '00:00:00.', '00:00:00.0000000001', '00:00', '']) {
    assert.equal(parseTimeOfDay(text), undefined, text);
  }
});

test('strings are ordered by their UTF-8 bytes', (): void => {
  assert.ok(compareStrings('a', 'b') < 0);
  assert.ok(compareStrings('ab', 'a') > 0);
  assert.ok(compareStrings('￿', '\u{10000}') < 0);
  assert.ok('￿' > '\u{10000}');
  assert.equal(compareStrings('€', '€'), 0);
});

test('UTF-8 is checked like it is decoded', (): void => {
  const texts: number[][] = [
    [],
    [0x61, 0x62],
    [0xc3, 0xa9],
    [0x61, 0xe2, 0x82, 0xac],
    [0xf0, 0x9f, 0x98, 0x80],
    [0x80],
    [0x61, 0xc3],
    [0xe2, 0x82],
    [0xc0, 0x80],
    [0xed, 0xa0, 0x80],
    [0xf4, 0x90, 0x80, 0x80],
    [0x61, 0xff],
  ];
  for (const text of texts) {
    const bytes: Uint8Array = Uint8Array.from(text);
    let isValid: boolean = true;
    try {
      decodeUtf8(bytes, 0, bytes.length);
    } catch {
      isValid = false;
    }
    if (isValid) {
      checkUtf8(bytes, 0, bytes.length);
    } else {
      assert.throws(() => checkUtf8(bytes, 0, bytes.length), String(text));
    }
  }
});
