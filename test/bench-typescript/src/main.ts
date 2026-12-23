/**
 * Times the TypeScript runtime on the generated code of the test schema, and writes a Markdown report.
 *
 * - `--quick` times each operation for a moment, only to check that it runs.
 * - `--only <dataset>` times only that dataset.
 *
 * @module
 */

import { type AnyDataset, datasets } from './datasets.ts';
import { check, COLUMNS, type Durations, time, type Timing } from './harness.ts';

/** The options of the command line. */
interface Options {
  /** The durations of each operation. */
  readonly durations: Durations;

  /** The name of the only dataset to time, or `undefined` for every one. */
  readonly only: string | undefined;
}

/** Reads the options from the `args`, and exits with an error on an argument it doesn't know. */
function parseArgs(args: string[]): Options {
  let durations: Durations = { warmup: 200, time: 1000 };
  let only: string | undefined = undefined;
  for (let index: number = 0; index < args.length; index++) {
    const arg: string = args[index]!;
    if (arg === '--quick') {
      durations = { warmup: 10, time: 20 };
    } else if (arg === '--only' && index + 1 < args.length) {
      only = args[++index]!;
    } else {
      fail(`unknown argument: ${arg}`);
    }
  }
  return { durations, only };
}

/** Writes the `message` to standard error, and exits with an error. */
function fail(message: string): never {
  console.error(message);
  console.error('usage: node src/main.ts [--quick] [--only <dataset>]');
  process.exit(2);
}

/** Formats a time of `nanos` nanoseconds with its unit. */
function formatTime(nanos: number): string {
  if (nanos < 1_000) {
    return `${nanos.toFixed(0)} ns`;
  }
  if (nanos < 1_000_000) {
    return `${(nanos / 1_000).toPrecision(3)} µs`;
  }
  return `${(nanos / 1_000_000).toPrecision(3)} ms`;
}

/** Gets the Markdown report of the `timings`. */
function report(timings: Timing[]): string {
  const header: string[] = ['Dataset', 'Bytes', ...COLUMNS];
  const rows: string[][] = timings.map((t: Timing): string[] => [
    t.name,
    t.bytes.toLocaleString('en-US'),
    ...COLUMNS.map((column): string => formatTime(t.times.get(column)!)),
  ]);
  const line = (cells: string[]): string => `| ${cells.join(' | ')} |`;
  return [
    `# proto-packet (TypeScript), Node ${process.versions.node}`,
    '',
    'The median time of one call of each operation.',
    '',
    line(header),
    line(header.map((): string => '---')),
    ...rows.map(line),
  ].join('\n');
}

const options: Options = parseArgs(process.argv.slice(2));
const selected: AnyDataset[] = datasets().filter(
  (d: AnyDataset): boolean => options.only === undefined || d.name.startsWith(options.only),
);
if (selected.length === 0) {
  fail(`unknown dataset: ${options.only}`);
}
selected.forEach(check);
console.log(report(selected.map((d: AnyDataset): Timing => time(d, options.durations))));
