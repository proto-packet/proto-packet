/**
 * The datasets of the benchmarks: values of the types of the test schema, and how each is read and built.
 *
 * @module
 */

import { type Build, compareStrings, mapList, mapMap, type PacketClass, type PacketRef, type Type } from 'proto-packet';
import {
  Collections,
  CollectionsRef,
  type CollectionsView,
  type Entry,
} from '../../test-typescript/src/messages/collections.ts';
import {
  GeneralFields as GeneralMessage,
  GeneralFieldsRef as GeneralMessageRef,
  type GeneralFieldsView as GeneralMessageView,
  IntegerFields as IntegerMessage,
  IntegerFieldsRef as IntegerMessageRef,
  type IntegerFieldsView as IntegerMessageView,
} from '../../test-typescript/src/messages/fields.ts';
import {
  GeneralFields,
  GeneralFieldsRef,
  type GeneralFieldsView,
  IntegerFields,
  IntegerFieldsRef,
  type IntegerFieldsView,
} from '../../test-typescript/src/structs/fields.ts';
import {
  PlainLists,
  PlainListsRef,
  type PlainListsView,
  type Triangle,
} from '../../test-typescript/src/structs/plain.ts';
import {
  VariantMessage,
  VariantMessageRef,
  type VariantMessageView,
} from '../../test-typescript/src/variants/fields.ts';
import type { Shape, ShapeView } from '../../test-typescript/src/variants/shapes.ts';
import { type Face, faces, type Figure, figures, type LogLine, logLines, Random, type User, users } from './model.ts';

/**
 * A dataset: a value of a type, with the functions that read it and build it.
 *
 * - The native value and the ref are both views, so a function of the view reads either.
 */
export interface Dataset<T extends V, R extends PacketRef<T> & V, V> {
  /** The name, with the flavour of the type when there are two. (ex: `small (struct)`) */
  readonly name: string;

  /** The type. */
  readonly type: Type<T>;

  /** The class of the refs. */
  readonly ref: PacketClass<T, R>;

  /** The value. */
  readonly value: T;

  /** Builds the value from the data of the program, as a builder. */
  build(): Build<T>;

  /** Reads every field of the `view` into a checksum. */
  readAll(view: V): number;

  /** Reads one field of the `view`, of its last element when it has a list. */
  readOne(view: V): unknown;
}

/** A dataset of any type. */
export type AnyDataset = Dataset<unknown, PacketRef<unknown>, unknown>;

/** The number of elements of a dataset of a list or a map. */
const COUNT: number = 10_000;

/** Gets the checksum of the `value`: its length, its first code unit and its last one. */
function text(value: string): number {
  return value.length + value.charCodeAt(0) + value.charCodeAt(value.length - 1);
}

/** Gets the checksum of the general fields of the `view`. */
function generalSum(view: GeneralFieldsView | GeneralMessageView): number {
  return (view.one ? 1 : 0) + text(view.two!) + text(view.three!) + text(view.four!);
}

/** Gets the checksum of the integer fields of the `view`. */
function integerSum(view: IntegerFieldsView | IntegerMessageView): number {
  const small: number = view.one! + view.two! + view.three! + view.six! + view.seven! + view.eight!;
  return small + Number(BigInt.asIntN(32, view.four! + view.five! + view.nine! + view.ten!));
}

/** Gets the `small` datasets: a user of mixed fields, as a struct and as a message. */
function small(): AnyDataset[] {
  const user: User = users(new Random(1), 1)[0]!;
  const build = (): GeneralFields => ({ one: user.active, two: user.id, three: user.initial, four: user.name });
  const struct: Dataset<GeneralFields, GeneralFieldsRef, GeneralFieldsView> = {
    name: 'small (struct)',
    type: GeneralFields,
    ref: GeneralFieldsRef,
    value: build(),
    build,
    readAll: generalSum,
    readOne: (view: GeneralFieldsView): string => view.four,
  };
  const message: Dataset<GeneralMessage, GeneralMessageRef, GeneralMessageView> = {
    name: 'small (message)',
    type: GeneralMessage,
    ref: GeneralMessageRef,
    value: build(),
    build,
    readAll: generalSum,
    readOne: (view: GeneralMessageView): string | undefined => view.four,
  };
  return [struct, message];
}

/** Gets the `integers` datasets: an integer of each size, with 64 and 128 bits as bigints. */
function integers(): AnyDataset[] {
  const random: Random = new Random(2);
  const wide = (): bigint => (BigInt(random.next()) << 32n) | BigInt(random.next());
  const value: IntegerFields = {
    one: random.below(256),
    two: random.below(65_536),
    three: random.next(),
    four: wide(),
    five: (wide() << 64n) | wide(),
    six: random.below(256) - 128,
    seven: random.below(65_536) - 32_768,
    eight: random.next() | 0,
    nine: BigInt.asIntN(64, wide()),
    ten: BigInt.asIntN(128, (wide() << 64n) | wide()),
  };
  const struct: Dataset<IntegerFields, IntegerFieldsRef, IntegerFieldsView> = {
    name: 'integers (struct)',
    type: IntegerFields,
    ref: IntegerFieldsRef,
    value,
    build: (): IntegerFields => ({ ...value }),
    readAll: integerSum,
    readOne: (view: IntegerFieldsView): bigint => view.ten,
  };
  const message: Dataset<IntegerMessage, IntegerMessageRef, IntegerMessageView> = {
    name: 'integers (message)',
    type: IntegerMessage,
    ref: IntegerMessageRef,
    value,
    build: (): IntegerMessage => ({ ...value }),
    readAll: integerSum,
    readOne: (view: IntegerMessageView): bigint | undefined => view.ten,
  };
  return [struct, message];
}

/** Gets the `log` dataset: requests of a path and a status, as a list of messages. */
function log(): Dataset<Collections, CollectionsRef, CollectionsView> {
  const rows: LogLine[] = logLines(new Random(3), COUNT);
  const entry = (row: LogLine): Entry => ({ key: row.path, value: row.status });
  return {
    name: 'log',
    type: Collections,
    ref: CollectionsRef,
    value: { three: rows.map(entry) },
    build: (): Build<Collections> => ({ three: mapList(rows, entry) }),
    readAll(view: CollectionsView): number {
      let sum: number = 0;
      for (const e of view.three!) {
        sum += text(e.key!) + e.value!;
      }
      return sum;
    },
    readOne: (view: CollectionsView): number | undefined => view.three!.at(-1)!.value,
  };
}

/** Gets the `mesh` dataset: triangles of 12 `f32` values, as a list of structs. */
function mesh(): Dataset<PlainLists, PlainListsRef, PlainListsView> {
  const rows: Face[] = faces(new Random(4), COUNT);
  const triangle = (face: Face): Triangle => ({
    corners: face.corners.map(([x, y, z]: readonly [number, number, number]) => ({ x, y, z })),
    normal: { x: face.normal[0], y: face.normal[1], z: face.normal[2] },
  });
  const lists = { one: [], two: [], four: [], five: [], six: [], seven: [], eight: [] };
  return {
    name: 'mesh',
    type: PlainLists,
    ref: PlainListsRef,
    value: { ...lists, three: rows.map(triangle) },
    build: (): Build<PlainLists> => ({ ...lists, three: mapList(rows, triangle) }),
    readAll(view: PlainListsView): number {
      let sum: number = 0;
      for (const t of view.three) {
        for (const corner of t.corners) {
          sum += corner.x + corner.y + corner.z;
        }
        sum += t.normal.x + t.normal.y + t.normal.z;
      }
      return sum;
    },
    readOne: (view: PlainListsView): number => view.three.at(-1)!.normal.z,
  };
}

/** Gets the checksum of the `shape`. */
function shapeSum(shape: ShapeView): number {
  switch (shape.case) {
    case 'Circle':
      return shape.value;
    case 'Square':
      return shape.value.x + shape.value.y;
    case 'Text':
      return text(shape.value);
    case 'Flag':
      return shape.value ? 1 : 0;
    default:
      return shape.tag;
  }
}

/** Gets the `variants` dataset: shapes of each case, as a list of variants. */
function variants(): Dataset<VariantMessage, VariantMessageRef, VariantMessageView> {
  const rows: Figure[] = figures(new Random(5), COUNT);
  const shape = (figure: Figure): Shape => {
    switch (figure.kind) {
      case 'circle':
        return { case: 'Circle', value: figure.size };
      case 'square':
        return { case: 'Square', value: { x: figure.size, y: figure.size >>> 1 } };
      case 'text':
        return { case: 'Text', value: figure.label };
      default:
        return { case: 'Flag', value: figure.size % 2 === 1 };
    }
  };
  return {
    name: 'variants',
    type: VariantMessage,
    ref: VariantMessageRef,
    value: { two: rows.map(shape) },
    build: (): Build<VariantMessage> => ({ two: mapList(rows, shape) }),
    readAll(view: VariantMessageView): number {
      let sum: number = 0;
      for (const s of view.two!) {
        sum += shapeSum(s);
      }
      return sum;
    },
    readOne: (view: VariantMessageView): string | null => view.two!.at(-1)!.case,
  };
}

/** Gets the `map` dataset: requests by their paths, as a map of strings to `u32` values. */
function map(): Dataset<Collections, CollectionsRef, CollectionsView> {
  const rows: LogLine[] = logLines(new Random(6), COUNT);
  const sorted: LogLine[] = [...new Map(rows.map((r: LogLine): [string, LogLine] => [r.path, r])).values()].sort(
    (a: LogLine, b: LogLine): number => compareStrings(a.path, b.path),
  );
  const entry = (row: LogLine): [string, number] => [row.path, row.status];
  return {
    name: 'map',
    type: Collections,
    ref: CollectionsRef,
    value: { seven: new Map(rows.map(entry)) },
    build: (): Build<Collections> => ({ seven: mapMap(sorted, entry) }),
    readAll(view: CollectionsView): number {
      let sum: number = 0;
      for (const [key, value] of view.seven!) {
        sum += text(key) + value;
      }
      return sum;
    },
    readOne: (view: CollectionsView): number | undefined => view.seven!.get(sorted[sorted.length >> 1]!.path),
  };
}

/** Gets every dataset. */
export function datasets(): AnyDataset[] {
  return [...small(), ...integers(), log(), mesh(), variants(), map()];
}
