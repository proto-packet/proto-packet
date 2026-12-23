/**
 * The seeds of the fuzz targets, which `node seeds.ts <folder>` writes to a folder for each target.
 *
 * - The seeds of `decode` are the bytes of each test vector, and those of `json` its JSON.
 * - The inputs in `inputs/<target>/` are seeds of their target too, as the hex text of their bytes.
 *
 * @module
 */

import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { bytes, readVectors, type Vector } from '../test-typescript/tests/support.ts';

/** The folder of the inputs that are kept as seeds, with a folder for each target. */
const INPUTS: URL = new URL('inputs/', import.meta.url);

/** Gets the name of the seed of a test vector with the `bytes`. */
function vectorName(bytes: Uint8Array): string {
  return `vector-${createHash('sha1').update(bytes).digest('hex')}`;
}

/** Adds a seed of each of the `vectors` to the `seeds`, which is its `encoded` bytes. */
function addVectors(seeds: Map<string, Uint8Array>, vectors: Vector[], encoded: (v: Vector) => Uint8Array): void {
  for (const vector of vectors) {
    const seed: Uint8Array = encoded(vector);
    seeds.set(vectorName(seed), seed);
  }
}

/** Adds the inputs in the `folder` to the `seeds`, by their file names, from the hex text of their bytes. */
function addInputs(seeds: Map<string, Uint8Array>, folder: URL): void {
  if (existsSync(folder)) {
    for (const file of readdirSync(folder).sort()) {
      seeds.set(file.replace(/\.hex$/, ''), bytes(readFileSync(new URL(file, folder), 'utf8').trim()));
    }
  }
}

/** Gets the seeds of each target, by their names. */
export function seedsOf(): Map<string, Map<string, Uint8Array>> {
  const vectors: Vector[] = readVectors();
  const decode: Map<string, Uint8Array> = new Map();
  const json: Map<string, Uint8Array> = new Map();
  addVectors(decode, vectors, (v: Vector): Uint8Array => bytes(v.hex));
  addVectors(json, vectors, (v: Vector): Uint8Array => new TextEncoder().encode(v.json));
  const seeds: Map<string, Map<string, Uint8Array>> = new Map([
    ['decode', decode],
    ['json', json],
  ]);
  for (const [target, inputs] of seeds) {
    addInputs(inputs, new URL(`${target}/`, INPUTS));
  }
  return seeds;
}

/** Writes the seeds of each target to its folder in the `folder`. */
function writeSeeds(folder: string): void {
  for (const [target, seeds] of seedsOf()) {
    const path: string = `${folder}/${target}`;
    mkdirSync(path, { recursive: true });
    for (const [name, seed] of seeds) {
      writeFileSync(`${path}/${name}`, seed);
    }
  }
}

if (import.meta.main) {
  const folder: string | undefined = process.argv[2];
  if (folder === undefined) {
    console.error('usage: node seeds.ts <folder>');
    process.exit(2);
  }
  writeSeeds(folder);
}
