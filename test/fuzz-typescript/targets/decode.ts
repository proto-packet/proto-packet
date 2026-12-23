/**
 * Checks any bytes as an encoding of each generated struct, message and variant.
 *
 * - Bytes that aren't valid fail with a `PacketError`, in every form.
 * - Bytes that are valid read the same in every form, and a buf owns a copy of them.
 * - Bytes that are valid are the one encoding of their value, so each form encodes back to them.
 *
 * @module
 */

import assert from 'node:assert/strict';
import { PacketError } from 'proto-packet';
import { checkForm, hex } from '../../test-typescript/tests/support.ts';
import { classesOf, type Forms, TYPES } from './support.ts';

/** Checks the `bytes` as an encoding of the type of the `forms`. */
function checkType(forms: Forms, bytes: Uint8Array): void {
  let value: unknown;
  try {
    value = forms.type.decode(bytes);
  } catch (error: unknown) {
    assert.ok(error instanceof PacketError, `${forms.name}: ${String(error)}`);
    for (const form of classesOf(forms)) {
      assert.throws(() => new form(bytes), PacketError, forms.name);
    }
    return;
  }
  const encoded: string = hex(bytes);
  assert.equal(hex(forms.type.encode(value)), encoded, forms.name);
  for (const form of classesOf(forms)) {
    checkForm(forms.type, value, new form(bytes), encoded);
  }
  assert.notEqual(new forms.buf(bytes).$bytes.buffer, bytes.buffer, forms.name);
}

/** Checks the `data` as an encoding of each type. */
export function fuzz(data: Uint8Array): void {
  for (const forms of TYPES) {
    checkType(forms, data);
  }
}
