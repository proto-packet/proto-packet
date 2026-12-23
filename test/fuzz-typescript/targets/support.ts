/**
 * The generated types that the fuzz targets check.
 *
 * @module
 */

import { readdirSync } from 'node:fs';
import type { PacketClass, PacketRef, Type } from 'proto-packet';

/** A class of the refs of a type. */
export type RefClass = PacketClass<unknown, PacketRef<unknown>>;

/** A generated struct, message or variant, with the classes of its forms. */
export interface Forms {
  /** The name of the type, after the path of its module. (ex: `structs.plain.Vector`) */
  readonly name: string;

  /** The type. */
  readonly type: Type<unknown>;

  /** The class of its refs. */
  readonly ref: RefClass;

  /** The class of its muts, which only a struct has. */
  readonly mut: RefClass | undefined;

  /** The class of its bufs. */
  readonly buf: RefClass;
}

/** The folder of the generated code of the test schema. */
const SOURCE: URL = new URL('../../test-typescript/src/', import.meta.url);

/**
 * Gets the forms of each struct, message and variant of the generated code in the `folder`.
 *
 * - A type with a ref is one of them, so an enum isn't.
 */
async function typesOf(folder: URL): Promise<Forms[]> {
  const files: string[] = readdirSync(folder, { recursive: true, encoding: 'utf8' });
  const types: Forms[] = [];
  for (const file of files.filter((f: string): boolean => f.endsWith('.ts')).sort()) {
    const module: Record<string, unknown> = await import(new URL(file, folder).href);
    for (const [name, type] of Object.entries(module)) {
      const ref: unknown = module[`${name}Ref`];
      if (ref !== undefined) {
        types.push({
          name: `${file.slice(0, -'.ts'.length).replaceAll('/', '.')}.${name}`,
          type: type as Type<unknown>,
          ref: ref as RefClass,
          mut: module[`${name}Mut`] as RefClass | undefined,
          buf: module[`${name}Buf`] as RefClass,
        });
      }
    }
  }
  return types;
}

/** Each struct, message and variant of the test schema. */
export const TYPES: readonly Forms[] = await typesOf(SOURCE);

/** Gets the classes of the forms that are made from bytes: the ref, the mut of a struct and the buf. */
export function classesOf(forms: Forms): RefClass[] {
  return forms.mut === undefined ? [forms.ref, forms.buf] : [forms.ref, forms.mut, forms.buf];
}
