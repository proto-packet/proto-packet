/**
 * The harness: checks that a dataset reads back the same, and then times each operation of it with tinybench.
 *
 * @module
 */

import assert from 'node:assert/strict';
import { Bench, type Task } from 'tinybench';
import type { AnyDataset } from './datasets.ts';

/** The operations that are timed, in the order of the columns of the report. */
export const COLUMNS = [
  'encode',
  'build',
  'decode',
  'validate',
  'read all',
  'read one',
  'to JSON',
  'from JSON',
] as const;

/** An operation that is timed. */
export type Column = (typeof COLUMNS)[number];

/** The times of the operations of a dataset. */
export interface Timing {
  /** The name of the dataset. */
  readonly name: string;

  /** The number of encoded bytes. */
  readonly bytes: number;

  /** The median time of one call of each operation, in nanoseconds. */
  readonly times: ReadonlyMap<Column, number>;
}

/** How long each operation is timed for. */
export interface Durations {
  /** The milliseconds of the warmup. */
  readonly warmup: number;

  /** The milliseconds of the samples. */
  readonly time: number;
}

/** The result of the last call, which is kept so the call can't be optimized away. */
const SINK: { value: unknown } = { value: undefined };

/** Gets the operation of each column of the `dataset`. */
function operations(dataset: AnyDataset): Map<Column, () => unknown> {
  const { type, value } = dataset;
  const bytes: Uint8Array = type.encode(value);
  const json: string = type.toJson(value);
  const ref: unknown = new dataset.ref(bytes);
  return new Map<Column, () => unknown>([
    ['encode', (): unknown => type.encode(value)],
    ['build', (): unknown => type.encode(dataset.build())],
    ['decode', (): unknown => type.decode(bytes)],
    ['validate', (): unknown => new dataset.ref(bytes)],
    ['read all', (): unknown => dataset.readAll(new dataset.ref(bytes))],
    ['read one', (): unknown => dataset.readOne(ref)],
    ['to JSON', (): unknown => type.toJson(value)],
    ['from JSON', (): unknown => type.fromJson(json)],
  ]);
}

/**
 * Checks that the `dataset` reads back the same in every operation, so a broken one can't post a fast time.
 *
 * - Its builder encodes to the bytes of its value, and its bytes and its JSON read back as its value.
 * - Its ref reads the same checksum and the same field as its value.
 */
export function check(dataset: AnyDataset): void {
  const { name, type, value } = dataset;
  const bytes: Uint8Array = type.encode(value);
  assert.deepEqual(type.encode(dataset.build()), bytes, name);
  assert.ok(type.equals(type.decode(bytes), value), name);
  assert.ok(type.equals(type.fromJson(type.toJson(value)), value), name);
  const ref: unknown = new dataset.ref(bytes);
  assert.equal(dataset.readAll(ref), dataset.readAll(value), name);
  assert.equal(dataset.readOne(ref), dataset.readOne(value), name);
}

/** The nanoseconds of the shortest sample, since the timer of a Mac ticks every 42 ns. */
const SAMPLE_NANOS: number = 20_000;

/** Gets the number of calls of the `operation` in a sample, so a sample takes at least {@link SAMPLE_NANOS}. */
function callsOf(operation: () => unknown): number {
  for (let calls: number = 1; ; calls *= 2) {
    const start: bigint = process.hrtime.bigint();
    for (let call: number = 0; call < calls; call++) {
      SINK.value = operation();
    }
    if (Number(process.hrtime.bigint() - start) >= SAMPLE_NANOS) {
      return calls;
    }
  }
}

/** Times each operation of the `dataset` for the `durations`. */
export function time(dataset: AnyDataset, durations: Durations): Timing {
  const bench: Bench = new Bench({ time: durations.time, warmupTime: durations.warmup, throws: true });
  const calls: Map<Column, number> = new Map();
  for (const [column, operation] of operations(dataset)) {
    const count: number = callsOf(operation);
    calls.set(column, count);
    bench.add(column, (): void => {
      for (let call: number = 0; call < count; call++) {
        SINK.value = operation();
      }
    });
  }
  const times: Map<Column, number> = new Map();
  for (const task of bench.runSync()) {
    times.set(task.name as Column, median(task) / calls.get(task.name as Column)!);
  }
  return { name: dataset.name, bytes: dataset.type.encode(dataset.value).length, times };
}

/** Gets the median time of a sample of the `task`, in nanoseconds. */
function median(task: Task): number {
  const result: Task['result'] = task.result;
  assert.ok(result.state === 'completed', `${task.name}: ${result.state}`);
  return result.latency.p50 * 1e6;
}
