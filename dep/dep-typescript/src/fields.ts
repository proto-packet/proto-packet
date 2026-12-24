/**
 * The fields of a struct or a message, which are got and set by their names or their tag numbers.
 *
 * - A program uses these for a value whose type it only has at runtime.
 *
 * @module
 */

import { invalidValue } from './error.ts';
import type { UnknownField } from './types.ts';

/** A field of a struct or a message. */
export interface FieldInfo {
  /** The schema name. (ex: `drawing_id`) */
  readonly name: string;

  /** The name of its property. (ex: `drawingId`) */
  readonly property: string;

  /** The tag number, or `undefined` for a field of a struct. */
  readonly tag: number | undefined;

  /** Whether the field can be absent, which is `true` for each field of a message. */
  readonly optional: boolean;
}

/** The functions of a struct that get and set a field by its schema name. */
export interface StructAccess<T, R> {
  /** Gets the field with the `name` of the `value` or its ref, which is `undefined` when absent. */
  getField(value: T | R, name: string): unknown;

  /** Sets the field with the `name`, or removes an optional one with `undefined`. */
  setField(value: T, name: string, field: unknown): void;
}

/**
 * The functions of a message that get and set a field by its schema name or its tag number.
 *
 * - A field with a tag number the message doesn't have is an unknown field, whose value is its encoded bytes.
 */
export interface MessageAccess<T, R> {
  /** Gets the field with the `key` of the `value` or its ref, which is `undefined` when absent. */
  getField(value: T | R, key: string | number): unknown;

  /** Sets the field with the `key`, or removes it with `undefined`. */
  setField(value: T, key: string | number, field: unknown): void;

  /** Removes the field with the `key`. Gets if it was present. */
  clearField(value: T, key: string | number): boolean;
}

/** The properties of a value, by their names. */
type Properties = Record<string, unknown>;

/** Checks if the `tag` is a tag number, from 1 to 65,535. */
export function isTag(tag: unknown): tag is number {
  return Number.isInteger(tag) && (tag as number) >= 1 && (tag as number) <= 0xffff;
}

/** Creates the access to the `fields` of a struct. */
export function structAccess<T, R>(fields: readonly FieldInfo[]): StructAccess<T, R> {
  const properties: Map<string | number, string> = byKey(fields);
  return {
    getField: (value: T | R, name: string): unknown => (value as Properties)[known(properties, name)],
    setField: (value: T, name: string, field: unknown): void =>
      setProperty(value as Properties, known(properties, name), field),
  };
}

/** Creates the access to the `fields` of a message. */
export function messageAccess<T, R>(fields: readonly FieldInfo[]): MessageAccess<T, R> {
  const properties: Map<string | number, string> = byKey(fields);
  const getField = (value: T | R, key: string | number): unknown => {
    if (isTag(key) && !properties.has(key)) {
      return unknownOf(value).find((field: UnknownField): boolean => field.tag === key)?.bytes;
    }
    return (value as Properties)[known(properties, key)];
  };
  const setField = (value: T, key: string | number, field: unknown): void => {
    if (isTag(key) && !properties.has(key)) {
      setUnknown(value as Properties, key, field);
    } else {
      setProperty(value as Properties, known(properties, key), field);
    }
  };
  return {
    getField,
    setField,
    clearField: (value: T, key: string | number): boolean => {
      const isPresent: boolean = getField(value, key) !== undefined;
      if (isPresent) {
        setField(value, key, undefined);
      }
      return isPresent;
    },
  };
}

/** Gets the property of each of the `fields`, by its schema name and its tag number if it has one. */
function byKey(fields: readonly FieldInfo[]): Map<string | number, string> {
  const properties: Map<string | number, string> = new Map();
  for (const field of fields) {
    properties.set(field.name, field.property);
    if (field.tag !== undefined) {
      properties.set(field.tag, field.property);
    }
  }
  return properties;
}

/** Gets the property of the field with the `key`, which must be a field of the type. */
function known(properties: Map<string | number, string>, key: string | number): string {
  const property: string | undefined = properties.get(key);
  if (property === undefined) {
    throw invalidValue(`a field of the type, got \`${key}\``);
  }
  return property;
}

/** Sets the `property` of the `value`, or removes it when the `field` is `undefined`. */
function setProperty(value: Properties, property: string, field: unknown): void {
  if (field === undefined) {
    delete value[property];
  } else {
    value[property] = field;
  }
}

/** Gets the unknown fields of the `value` of a message. */
function unknownOf(value: unknown): readonly UnknownField[] {
  return (value as { $unknown?: UnknownField[] }).$unknown ?? [];
}

/** Sets the unknown field with the `tag` to its `bytes`, or removes it when they are `undefined`. */
function setUnknown(value: Properties, tag: number, bytes: unknown): void {
  if (bytes !== undefined && !(bytes instanceof Uint8Array)) {
    throw invalidValue('the bytes of an unknown field');
  }
  const unknown: UnknownField[] = unknownOf(value).filter((field: UnknownField): boolean => field.tag !== tag);
  if (bytes !== undefined) {
    unknown.push({ tag, bytes });
    unknown.sort((a: UnknownField, b: UnknownField): number => a.tag - b.tag);
  }
  setProperty(value, '$unknown', unknown.length === 0 ? undefined : unknown);
}
