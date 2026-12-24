import assert from 'node:assert/strict';
import { readdirSync } from 'node:fs';
import { test, type TestContext } from 'node:test';
import { seedsOf } from '../seeds.ts';

/** The folder of the fuzz targets, besides their support module. */
const TARGETS: URL = new URL('../targets/', import.meta.url);

/** A fuzz target: a function of the bytes of an input, which throws or rejects when the input fails. */
type Fuzz = (data: Uint8Array) => void | Promise<void>;

test('each target passes over its seeds', async (t: TestContext): Promise<void> => {
  const seeds: Map<string, Map<string, Uint8Array>> = await seedsOf();
  const targets: string[] = readdirSync(TARGETS).filter((file: string): boolean => file !== 'support.ts');
  assert.ok(targets.length > 0);
  for (const file of targets) {
    const target: string = file.slice(0, -'.ts'.length);
    const inputs: Map<string, Uint8Array> | undefined = seeds.get(target);
    assert.ok(inputs !== undefined && inputs.size > 0, `no seeds: ${target}`);
    const { fuzz }: { fuzz: Fuzz } = await import(new URL(file, TARGETS).href);
    for (const [name, input] of inputs) {
      // the fuzzer gives a Buffer, which a program may give too
      await assert.doesNotReject(async () => fuzz(Buffer.from(input)), `${target}/${name}`);
    }
    t.diagnostic(`${target}: ${inputs.size} seeds`);
  }
});
