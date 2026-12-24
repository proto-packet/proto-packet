/**
 * The generated types and the services that the fuzz targets check.
 *
 * @module
 */

import assert from 'node:assert/strict';
import { readdirSync } from 'node:fs';
import { type Format, type PacketClass, type PacketRef, type Service, ServiceError, type Type } from 'proto-packet';
import { Color } from '../../test-typescript/src/enums/colors.ts';
import {
  type Greeter,
  GreeterService,
  type GreetRequest,
  type GreetResponse,
  type Names,
  NamesService,
  SilentService,
} from '../../test-typescript/src/services.ts';
import type { Point } from '../../test-typescript/src/structs/nested.ts';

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

/** The greeter of the targets, whose numbers wrap. */
const greeter: Greeter = {
  async greet(_context: void, request: GreetRequest): Promise<GreetResponse> {
    if (request.name === undefined) {
      throw new ServiceError('BadRequest');
    }
    return { greeting: `Hello, ${request.name}!` };
  },
  async step(_context: void, request: Point): Promise<Point> {
    return { x: (request.x + 1) >>> 0, y: (request.y + 1) >>> 0 };
  },
  async color(_context: void, request: number): Promise<Color | null> {
    return request === 0 ? null : Color.fromTag(request);
  },
  async sum(_context: void, request: number[]): Promise<bigint> {
    return request.reduce((sum: bigint, value: number): bigint => sum + BigInt(value), 0n);
  },
};

/** The service with calls named like keywords of the targets, whose numbers wrap. */
const names: Names = {
  async type(_context: void, request: number): Promise<number> {
    return (request + 1) >>> 0;
  },
  async self(_context: void, request: number): Promise<number> {
    return (request + 2) >>> 0;
  },
  async handle(_context: void, request: number): Promise<number> {
    return (request + 3) >>> 0;
  },
  async new_(_context: void, request: number): Promise<number> {
    return (request + 4) >>> 0;
  },
};

/** The service with a call of a message, a struct, an enum and a list. */
export const GREETER: Service = new GreeterService(greeter);

/** The service with calls named like keywords. */
export const NAMES: Service = new NamesService(names);

/** Each service, with one that has no calls. */
export const SERVICES: readonly Service[] = [GREETER, NAMES, new SilentService({})];

/**
 * Handles the `call` of the `service` with the `request` in the `format`.
 *
 * - It gets the response, or the error of the service. Any other error is thrown.
 */
export async function handle(
  service: Service,
  call: string,
  format: Format,
  request: Uint8Array,
): Promise<Uint8Array | ServiceError> {
  try {
    return await service.handle(undefined, call, format, request);
  } catch (error: unknown) {
    assert.ok(error instanceof ServiceError, `${service.name}/${call}: ${String(error)}`);
    return error;
  }
}
