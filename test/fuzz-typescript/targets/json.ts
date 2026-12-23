/**
 * Checks any bytes as the JSON of each generated struct, message and variant.
 *
 * - Text that isn't valid fails with a `PacketError`, and bytes that aren't UTF-8 are skipped.
 * - A value that is read must read back the same from its own JSON, which it writes the same.
 * - A value that is read must decode back the same from its encoding.
 *
 * @module
 */

import assert from 'node:assert/strict';
import { PacketError } from 'proto-packet';
import { type Forms, TYPES } from './support.ts';

/** The decoder of UTF-8, which fails on bytes that aren't UTF-8. */
const UTF8: TextDecoder = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });

/** Checks the `text` as the JSON of the type of the `forms`. */
function checkType(forms: Forms, text: string): void {
  let value: unknown;
  try {
    value = forms.type.fromJson(text);
  } catch (error: unknown) {
    assert.ok(error instanceof PacketError, `${forms.name}: ${String(error)}`);
    return;
  }
  const json: string = forms.type.toJson(value);
  const read: unknown = forms.type.fromJson(json);
  assert.equal(forms.type.toJson(read), json, forms.name);
  assert.ok(forms.type.equals(read, value), `${forms.name}: ${json}`);
  const decoded: unknown = forms.type.decode(forms.type.encode(value));
  assert.ok(forms.type.equals(decoded, value), `${forms.name}: ${json}`);
}

/** Checks the `data` as the JSON of each type. */
export function fuzz(data: Uint8Array): void {
  let text: string;
  try {
    text = UTF8.decode(data);
  } catch {
    return;
  }
  for (const forms of TYPES) {
    checkType(forms, text);
  }
}
