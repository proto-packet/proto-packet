import assert from 'node:assert/strict';
import { test } from 'node:test';
import { JsonNumber, JsonObject, parseJson, PacketError } from '../src/index.ts';

/** Checks that the JSON `text` fails to parse with `InvalidJson`. */
function rejects(text: string): void {
  assert.throws(
    (): unknown => parseJson(text),
    (error: unknown): boolean => error instanceof PacketError && error.reason === 'InvalidJson',
    text,
  );
}

test('JSON is parsed with its numbers as text', (): void => {
  const value: unknown = parseJson(' {"a": [1, -0.5e3, true, null, "x\\u00e9\\ud83d\\ude00"], "b": {}} ');
  assert.ok(value instanceof JsonObject);
  assert.deepEqual(value.keys, ['a', 'b']);
  const a: unknown = value.values[0];
  assert.ok(Array.isArray(a));
  assert.ok(a[0] instanceof JsonNumber);
  assert.equal(a[0].text, '1');
  assert.equal((a[1] as JsonNumber).text, '-0.5e3');
  assert.deepEqual(a.slice(2), [true, null, 'xé😀']);
  assert.equal(parseJson('123456789012345678901234567890') instanceof JsonNumber, true);
});

test('invalid JSON is rejected', (): void => {
  for (const text of [
    '',
    '01',
    '1.',
    '.5',
    '+1',
    '1e',
    '[1,]',
    '{"a":1,}',
    '{a:1}',
    "'a'",
    '"\\x"',
    '"\\ud800"',
    '"\t"',
    'nul',
    '[1] 2',
    'NaN',
    '\ud800',
  ]) {
    rejects(text);
  }
});

test('JSON keeps repeated keys, & nests at most 128 arrays & objects', (): void => {
  assert.deepEqual(parseJson('{"a":1,"a":2}'), new JsonObject(['a', 'a'], [new JsonNumber('1'), new JsonNumber('2')]));
  assert.ok(Array.isArray(parseJson('['.repeat(128) + ']'.repeat(128))));
  rejects('['.repeat(129) + ']'.repeat(129));
});
