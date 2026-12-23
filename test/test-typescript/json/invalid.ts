/**
 * Values that aren't the JSON of their types, which the type check must reject.
 *
 * @module
 */

import type { Table } from './dependencies/game/table.ts';
import type { JsonFields, JsonMessage } from './renames/json_types.ts';
import type { Tone, Value, Vec3 } from './renames/renames.ts';
import type { Color } from './src/enums/colors.ts';
import type { EnumMessage } from './src/enums/fields.ts';
import type { FloatFields, FloatMessage, Quads } from './src/numbers/floats.ts';
import type { Empty } from './src/structs/empty.ts';
import type { ClearNames } from './src/structs/names.ts';
import type { Signal } from './src/variants/empty_cases.ts';
import type { Shape } from './src/variants/shapes.ts';

/** The values, each with a line that fails the type check when it has no error. */
export const INVALID: unknown[] = [
  // Structs: a field that is missing, or null, or in camel case, or unknown
  // @ts-expect-error
  { name: 1 } satisfies ClearNames,
  // @ts-expect-error
  { name: 1, clear_name: null } satisfies ClearNames,
  // @ts-expect-error
  { name: 1, clearName: 2 } satisfies ClearNames,
  // @ts-expect-error
  { name: 1, clear_name: 2, other: 3 } satisfies ClearNames,

  // Empty types: a value that isn't an object, and a field
  // @ts-expect-error
  1 satisfies Empty,
  // @ts-expect-error
  { one: 1 } satisfies Empty,

  // Messages: a field that is undefined, or null
  // @ts-expect-error
  { one: undefined } satisfies FloatMessage,
  // @ts-expect-error
  { one: null } satisfies FloatMessage,

  // Numbers: a wide number that isn't text, and text that isn't the name of a float
  // @ts-expect-error
  { a: 1, b: 2 } satisfies Quads,
  // @ts-expect-error
  { one: '1.5' } satisfies FloatMessage,
  // @ts-expect-error
  { five: [null] } satisfies Partial<FloatFields>,

  // Renames: a TypeScript name, which the JSON doesn't have
  // @ts-expect-error
  { first: 1, set_y: 2 } satisfies Vec3,
  // @ts-expect-error
  'Deep' satisfies Tone,
  // @ts-expect-error
  { Int: 1 } satisfies Value,

  // Enums: a case that isn't declared, and the text of a tag number
  // @ts-expect-error
  'Purple' satisfies Color,
  // @ts-expect-error
  '1' satisfies Color,

  // Variants: a case that isn't declared, or with another value, or without one, or as a native value
  // @ts-expect-error
  { Hexagon: 1 } satisfies Shape,
  // @ts-expect-error
  { Circle: 'a' } satisfies Shape,
  // @ts-expect-error
  'Circle' satisfies Shape,
  // @ts-expect-error
  { case: 'Circle', value: 1 } satisfies Shape,
  // @ts-expect-error
  { Start: null } satisfies Signal,
  // @ts-expect-error
  'Pause' satisfies Signal,

  // Collections: a set, a map and bytes in the form of another
  // @ts-expect-error
  { byte_set: 'AQI=' } satisfies Partial<JsonFields>,
  // @ts-expect-error
  { entries: { true: 1 } } satisfies Partial<JsonFields>,
  // @ts-expect-error
  { wide: { '1': 1 } } satisfies Partial<JsonFields>,
  // @ts-expect-error
  { nested_options: [null] } satisfies Partial<JsonFields>,
  // @ts-expect-error
  { nested_option: 'One' } satisfies JsonMessage,
  // @ts-expect-error
  { three: { Purple: 'Max' } } satisfies EnumMessage,

  // Dependencies: a value of a type of a dependency
  // @ts-expect-error
  { bills: [{ amount: { units: '1', currency: 'Dollar' } }] } satisfies Table,
];
