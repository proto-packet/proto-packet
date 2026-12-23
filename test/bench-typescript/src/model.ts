/**
 * The data of a program that the benchmarks encode, made from a fixed seed so every run times the same bytes.
 *
 * @module
 */

/** A generator of pseudo-random numbers of 32 bits. (mulberry32) */
export class Random {
  /** The state. */
  private state: number;

  /** Creates a new generator from the `seed`. */
  constructor(seed: number) {
    this.state = seed >>> 0;
  }

  /** Gets the next number of 32 bits. */
  next(): number {
    this.state = (this.state + 0x6d2b79f5) >>> 0;
    let t: number = Math.imul(this.state ^ (this.state >>> 15), this.state | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return (t ^ (t >>> 14)) >>> 0;
  }

  /** Gets the next number below the `limit`. */
  below(limit: number): number {
    return this.next() % limit;
  }

  /** Gets the next `f32` from -1 to 1. */
  float(): number {
    return Math.fround(this.next() / 2 ** 31 - 1);
  }

  /** Gets the next word of 4 to 23 letters, where one word in 8 has an `é`, which isn't ASCII. */
  word(): string {
    const letters: string[] = Array.from({ length: 4 + this.below(20) }, (): string =>
      String.fromCharCode(97 + this.below(26)),
    );
    if (this.below(8) === 0) {
      letters[this.below(letters.length)] = 'é';
    }
    return letters.join('');
  }

  /** Gets the next uuid, in lowercase with hyphens. */
  uuid(): string {
    const hex: string = Array.from({ length: 4 }, (): string => this.next().toString(16).padStart(8, '0')).join('');
    return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
  }
}

/** A user, of mixed fields. */
export interface User {
  readonly active: boolean;
  readonly id: string;
  readonly initial: string;
  readonly name: string;
}

/** A line of an HTTP log, of a path and a status. */
export interface LogLine {
  readonly path: string;
  readonly status: number;
}

/** A triangle, of its three corners and its normal, each of three `f32` values. */
export interface Face {
  readonly corners: readonly (readonly [number, number, number])[];
  readonly normal: readonly [number, number, number];
}

/** A shape, of its kind and the values of each kind. */
export interface Figure {
  readonly kind: 'circle' | 'square' | 'text' | 'flag';
  readonly size: number;
  readonly label: string;
}

/** Gets the `count` of users. */
export function users(random: Random, count: number): User[] {
  return Array.from({ length: count }, (): User => {
    const name: string = random.word();
    return { active: random.below(2) === 1, id: random.uuid(), initial: name[0]!, name };
  });
}

/** Gets the `count` of log lines. */
export function logLines(random: Random, count: number): LogLine[] {
  return Array.from({ length: count }, (): LogLine => ({ path: random.word(), status: 200 + random.below(400) }));
}

/** Gets the `count` of faces. */
export function faces(random: Random, count: number): Face[] {
  const point = (): [number, number, number] => [random.float(), random.float(), random.float()];
  return Array.from({ length: count }, (): Face => ({ corners: [point(), point(), point()], normal: point() }));
}

/** Gets the `count` of figures. */
export function figures(random: Random, count: number): Figure[] {
  const kinds: Figure['kind'][] = ['circle', 'square', 'text', 'flag'];
  return Array.from({ length: count }, (): Figure => ({
    kind: kinds[random.below(kinds.length)]!,
    size: random.next(),
    label: random.word(),
  }));
}
