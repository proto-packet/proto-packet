import assert from 'node:assert/strict';
import { test } from 'node:test';
import { FormNames, ManyCases, NoCases } from '../src/enums/cases.ts';
import { Color } from '../src/enums/colors.ts';
import { checkOneEncoding, hex, throwsReason } from './support.ts';

test('a case is its name, & an unknown case its tag number', (): void => {
  assert.equal(hex(ManyCases.encode('Two')), '0200');
  assert.equal(ManyCases.decode(Uint8Array.of(3, 0)), 'Three');
  assert.equal(ManyCases.decode(Uint8Array.of(9, 0)), 9);
  assert.equal(hex(ManyCases.encode(9)), '0900');
  assert.equal(ManyCases.toJson('One'), '"One"');
  assert.equal(ManyCases.toJson(9), '9');
  assert.equal(ManyCases.fromJson('"Two"'), 'Two');
  assert.equal(ManyCases.fromJson('2'), 'Two');
  assert.equal(ManyCases.fromJson('"9"'), 9);
  assert.equal(NoCases.decode(Uint8Array.of(1, 0)), 1);
  assert.equal(FormNames.decode(FormNames.encode('View')), 'View');
  assert.equal(ManyCases.tag('Three'), 3);
  assert.equal(ManyCases.fromTag(1), 'One');
  checkOneEncoding(Color, Color.encode('Red'));
});

test('an enum is ordered by its tag numbers', (): void => {
  assert.ok(ManyCases.compare('One', 'Two') < 0);
  assert.ok(ManyCases.compare(9, 'Three') > 0);
});

test('invalid enums fail with their reason', (): void => {
  throwsReason(() => ManyCases.decode(Uint8Array.of(0, 0)), 'InvalidEnum');
  throwsReason(() => ManyCases.encode(2), 'InvalidValue');
  throwsReason(() => ManyCases.encode(0), 'InvalidValue');
  throwsReason(() => ManyCases.encode('Four' as ManyCases), 'InvalidValue');
  throwsReason(() => ManyCases.fromJson('"Four"'), 'InvalidJson');
  throwsReason(() => ManyCases.fromJson('0'), 'InvalidJson');
  throwsReason(() => ManyCases.fromJson('"02"'), 'InvalidJson');
});
