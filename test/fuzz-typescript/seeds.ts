/**
 * The seeds of the fuzz targets, which `node seeds.ts <folder>` writes to a folder for each target.
 *
 * - The seeds of `decode` are the bytes of each test vector, and those of `json` its JSON.
 * - The seeds of `setters` are the bytes of each test vector and of the next one of its type.
 * - The seeds of `services` are each request, each response and each unknown call of the service vectors.
 * - The seeds of `router` are the requests and the responses, after a query and a content type.
 * - The inputs in `inputs/<target>/` are seeds of their target too, as the hex text of their bytes.
 *
 * @module
 */

import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import type { Type } from 'proto-packet';
import { bytes, readVectors, typeOf, type Vector } from '../test-typescript/tests/support.ts';
import { type Forms, TYPES } from './targets/support.ts';

/** A test vector of a call of a service. */
interface CallVector {
  /** The name of the call. */
  readonly call: string;

  /** The format of the request and the response, which are hex in binary and text in JSON. */
  readonly format: 'binary' | 'json';

  /** The request. */
  readonly request: string;

  /** The response, or `undefined` when the call fails. */
  readonly response?: string;

  /** The HTTP status of the error of a call that fails. */
  readonly status?: number;
}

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

/** Reads the test vectors of the services that every language shares. */
function readCallVectors(): CallVector[] {
  return readFileSync(new URL('../vectors/services.jsonl', import.meta.url), 'utf8')
    .split('\n')
    .filter((line: string): boolean => line.length > 0)
    .map((line: string): CallVector => JSON.parse(line) as CallVector);
}

/** Gets the seeds of `services` and of `router`, from the test vectors of the services. */
function serviceSeeds(): [Map<string, Uint8Array>, Map<string, Uint8Array>] {
  const services: Map<string, Uint8Array> = new Map();
  const router: Map<string, Uint8Array> = new Map();
  for (const { call, format, request, response, status } of readCallVectors()) {
    if (status === 404) {
      services.set(`name-${call}`, Buffer.from(call));
    }
    const head: string = format === 'binary' ? 'fmt=binary\n\n' : '\napplication/json; charset=utf-8\n';
    for (const text of response === undefined ? [request] : [request, response]) {
      const body: Uint8Array = format === 'binary' ? bytes(text) : Buffer.from(text);
      services.set(vectorName(body), body);
      const seed: Uint8Array = Buffer.concat([Buffer.from(head), body]);
      router.set(vectorName(seed), seed);
    }
  }
  return [services, router];
}

/** Gets the seeds of `setters`, which pair each of the `vectors` with the next one of its type. */
async function setterSeeds(vectors: Vector[]): Promise<Map<string, Uint8Array>> {
  const seeds: Map<string, Uint8Array> = new Map();
  for (const [name, group] of Map.groupBy(vectors, (v: Vector): string => v.type)) {
    const type: Type<unknown> = await typeOf(name);
    const selector: number = TYPES.findIndex((forms: Forms): boolean => forms.type === type);
    group.forEach((vector: Vector, index: number): void => {
      const first: Uint8Array = bytes(vector.hex);
      const second: Uint8Array = bytes(group[(index + 1) % group.length]!.hex);
      // an enum has no setters, and the length of the first encoding is a byte
      if (selector >= 0 && first.length < 256) {
        const head: Uint8Array = Uint8Array.of(selector & 0xff, selector >> 8, first.length, index);
        const seed: Uint8Array = Buffer.concat([head, first, second]);
        seeds.set(vectorName(seed), seed);
      }
    });
  }
  return seeds;
}

/** Gets the seeds of each target, by their names. */
export async function seedsOf(): Promise<Map<string, Map<string, Uint8Array>>> {
  const vectors: Vector[] = readVectors();
  const decode: Map<string, Uint8Array> = new Map();
  const json: Map<string, Uint8Array> = new Map();
  addVectors(decode, vectors, (v: Vector): Uint8Array => bytes(v.hex));
  addVectors(json, vectors, (v: Vector): Uint8Array => new TextEncoder().encode(v.json));
  const [services, router]: [Map<string, Uint8Array>, Map<string, Uint8Array>] = serviceSeeds();
  const seeds: Map<string, Map<string, Uint8Array>> = new Map([
    ['decode', decode],
    ['json', json],
    ['router', router],
    ['services', services],
    ['setters', await setterSeeds(vectors)],
  ]);
  for (const [target, inputs] of seeds) {
    addInputs(inputs, new URL(`${target}/`, INPUTS));
  }
  return seeds;
}

/** Writes the seeds of each target to its folder in the `folder`. */
async function writeSeeds(folder: string): Promise<void> {
  for (const [target, seeds] of await seedsOf()) {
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
  await writeSeeds(folder);
}
