import assert from 'node:assert/strict';
import { spawnSync, type SpawnSyncReturns } from 'node:child_process';
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import type { FieldInfo, Type } from 'proto-packet';
import { bytes, readVectors } from './support.ts';

/** The folder of the test project. */
const PROJECT_DIR: string = fileURLToPath(new URL('..', import.meta.url));

/** The folder of the JSON types. */
const JSON_DIR: string = join(PROJECT_DIR, 'json');

/** The folder of the codecs of each folder of JSON types, which is the same schema project. */
const CODECS: ReadonlyMap<string, string> = new Map([
  ['src', 'src'],
  ['renames', 'renames'],
  ['dependencies/cards', 'dependencies/cards/src'],
  ['dependencies/core', 'dependencies/core/src'],
  ['dependencies/game', 'dependencies/game/src'],
]);

/** The generated type of a codec, with the members it has when it isn't an enum. */
type Codec = Type<unknown> & { readonly fields?: readonly FieldInfo[]; readonly cases?: readonly string[] };

/** The JSON that a codec writes for a value. */
interface Sample {
  /** The path of the module of the type in the folder of the JSON types. (ex: `src/structs/fields`) */
  readonly module: string;

  /** The TypeScript name of the type. */
  readonly name: string;

  /** The JSON text. */
  readonly json: string;
}

/** The base-64 text of 4 MiB, which is the size of the large arrays. */
const LARGE: string = Buffer.alloc(4194304).toString('base64');

/** The JSON of the values that the test vectors don't have, by the module and the name of their type. */
const VALUES: readonly (readonly [string, string, readonly string[]])[] = [
  ['src/boxing', 'Color', ['"Red"', '7']],
  ['src/boxing', 'Point', ['{"x":-1,"y":2}']],
  ['src/boxing', 'LargeStruct', [`{"large":"${LARGE}"}`]],
  ['src/boxing', 'LargeMessage', [`{"large":"${LARGE}"}`, '{}']],
  ['src/boxing', 'LargeVariant', [`{"Large":"${LARGE}"}`]],
  ['src/deprecated', 'OldPoint', ['{"x":1}']],
  ['src/deprecated', 'Sizes', ['{"width":1,"old_width":2,"old_names":["a"]}']],
  ['src/deprecated', 'OldLabel', ['{"text":"a"}']],
  ['src/deprecated', 'Label', ['{"text":"a","old_text":"b"}']],
  ['src/deprecated', 'Level', ['"Low"', '"Medium"', '3']],
  ['src/deprecated', 'Amount', ['{"Number":1}', '{"OldNumber":2}', '"Nothing"', '{"4":"AQI="}']],
  ['src/deprecated', 'Keyword', ['{"deprecated":true}']],
  ['src/enums/cases', 'NoCases', ['1']],
  ['src/enums/cases', 'OneCase', ['"One"', '2']],
  ['src/enums/cases', 'ManyCases', ['"One"', '"Two"', '"Three"', '4']],
  ['src/enums/cases', 'FormNames', ['"Ref"', '"View"', '3']],
  ['src/enums/colors', 'Color', ['"Red"', '"Green"', '"Blue"', '9']],
  ['src/enums/colors', 'ColorTwo', ['"Red"', '"Green"', '"Blue"', '"Alpha"', '9']],
  ['src/enums/colors', 'Level', ['"High"', '"Low"', '"Max"', '9']],
  ['src/levels/messages', 'Vine', ['{"length":1,"next":{"length":2}}']],
  ['src/levels/structs', 'Leaf', ['{"value":1}']],
  ['src/levels/structs', 'Twig', ['{"leaf":{"value":1}}']],
  ['src/levels/structs', 'Branch', ['{"buds":[],"labels":{},"next":{"buds":[{}],"labels":{}}}']],
  ['src/levels/variants', 'Fruit', ['{"Inner":{"Inner":{"Seed":1}}}']],
  ['src/messages/tags', 'UnorderedTags', ['{"two":"a"}']],
  ['src/renames', 'Node', ['{"value":1}']],
  ['src/renames', 'NodeLink', ['{"node":{"value":1}}']],
  ['src/renames', 'Shade', ['"Light"', '"Dark"', '3']],
  ['src/structs/optional_values', 'Color', ['"Red"', '"Green"', '3']],
  ['renames/renames', 'Vec3', ['{"x":1,"set_y":2}']],
  ['renames/renames', 'Map_', ['{"to_string":1,"constructor":2}']],
  [
    'renames/renames',
    'Labeled',
    ['{"name":"a","coords":{"x":1,"set_y":2},"map":{"to_string":1,"constructor":2}}', '{}'],
  ],
  ['renames/renames', 'Tone', ['"Light"', '"Dark"', '3']],
  ['renames/renames', 'Value', ['{"Number":1}', '{"Shade":"Dark"}', '{"3":"AQI="}']],
  ['renames/renames', 'C', ['{"value":1}']],
  ['renames/widths', 'NotificationPreferencesOfTheAccount', ['{"value":1}']],
  [
    'renames/widths',
    'WideTypes',
    [
      '{"preferences_by_preferences":[[{"value":1},{"value":2}]],' +
        '"lists_of_maps_of_preferences_by_name":[{"a":{"value":1}},{}],' +
        '"optional_preferences_by_account_name":{"a":{"value":1}}}',
      '{"preferences_by_preferences":[],"lists_of_maps_of_preferences_by_name":[]}',
    ],
  ],
  ['renames/widths', 'WideMessage', ['{"preferences_by_preferences":[[{"value":1},{"value":2}]]}']],
  ['renames/widths', 'WideVariant', ['{"PreferencesByPreferences":[[{"value":1},{"value":2}]]}']],
  ['renames/json_types', 'Key', ['"One"', '"Two"', '3']],
  [
    'renames/json_types',
    'JsonFields',
    [
      '{"nested_options":[[],[null],[7]],"optional_nested_option":["NaN"],"optional_floats":[null,1.5,"-Infinity"],' +
        '"byte_set":[1,2],"entries":[[false,null],[true,1]],"optional_keys":[[null,1],["Two",2],[3,3]],' +
        '"wide":{"18446744073709551615":"18446744073709551615"},"by_enum":{"One":{"a":"AQI="},"3":{}}}',
      '{"nested_options":[],"optional_nested_option":[null],"optional_floats":[],"byte_set":[],"entries":[],' +
        '"optional_keys":[],"wide":{},"by_enum":{}}',
      '{"nested_options":[],"optional_nested_option":[],"optional_floats":[],"byte_set":[],"entries":[],' +
        '"optional_keys":[],"wide":{},"by_enum":{}}',
      '{"nested_options":[],"optional_floats":[],"byte_set":[],"entries":[],"optional_keys":[],"wide":{},"by_enum":{}}',
    ],
  ],
  [
    'renames/json_types',
    'JsonMessage',
    ['{"nested_option":[]}', '{"nested_option":[null]}', '{"nested_option":["One"]}'],
  ],
  ['renames/json_types', 'JsonCase', ['{"NestedOption":[]}', '{"NestedOption":[null]}', '{"NestedOption":["1"]}']],
  ['dependencies/core/money', 'Currency', ['"Dollar"', '"Euro"', '3']],
  ['dependencies/core/money', 'Amount', ['{"units":1,"currency":"Dollar"}']],
  ['dependencies/core/money', 'Bill', ['{"amount":{"units":1,"currency":3},"note":"a"}']],
  ['dependencies/core/money', 'Payment', ['{"Cash":{"units":1,"currency":"Euro"}}', '"Later"', '{"7":"AQI="}']],
  ['dependencies/core/shapes', 'Point', ['{"x":1,"y":2}']],
  ['dependencies/core/shapes', 'Tree', ['{"point":{"x":1,"y":2},"branches":[{"point":{"x":3,"y":4},"branches":[]}]}']],
  ['dependencies/core/shapes', 'Trail', ['{"points":[{"x":1,"y":2}]}']],
  ['dependencies/core/shapes', 'Stride', ['{"distance":1}']],
  ['dependencies/cards/deck', 'Card', ['{"rank":1,"price":{"units":1,"currency":"Dollar"}}']],
  [
    'dependencies/cards/deck',
    'Deck',
    [
      '{"cards":[{"rank":1,"price":{"units":1,"currency":"Dollar"}}],' +
        '"prices":{"Euro":{"units":1,"currency":"Euro"},"3":{"units":1,"currency":3}}}',
    ],
  ],
  [
    'dependencies/game/table',
    'Seat',
    [
      '{"place":{"x":1,"y":2},"path":[{"x":1,"y":2}],"tip":{"units":1,"currency":"Dollar"},"currency":"Euro",' +
        '"hand":[{"rank":1,"price":{"units":1,"currency":"Dollar"}}]}',
      '{"place":{"x":1,"y":2},"path":[],"currency":3,"hand":[]}',
    ],
  ],
  ['dependencies/game/table', 'Stake', ['{"amount":{"units":1,"currency":"Dollar"}}']],
  ['dependencies/game/table', 'Segment', ['{"start":{"x":1,"y":2},"end":{"x":3,"y":4}}']],
  ['dependencies/game/table', 'Chain', ['{"next":{"trail":{"points":[]}},"trail":{"points":[{"x":1,"y":2}]}}', '{}']],
  [
    'dependencies/game/table',
    'Round',
    [
      '{"stake":{"amount":{"units":1,"currency":"Dollar"}},"steps":[{"distance":1},{"distance":2}],' +
        '"currency":"Euro","payment":"Later"}',
      '{"steps":[{"distance":1},{"distance":2}]}',
    ],
  ],
  [
    'dependencies/game/table',
    'Table',
    [
      '{"seats":[{"place":{"x":1,"y":2},"path":[],"currency":"Euro","hand":[]}],"deck":{"cards":[]},' +
        '"bills":[{"note":"a"}],"payments":{"Dollar":"Later"},"paid":[{"note":"b"}],' +
        '"tree":{"point":{"x":1,"y":2},"branches":[]},"boxed":{"rank":1,"price":{"units":1,"currency":"Dollar"}}}',
      '{}',
    ],
  ],
  [
    'dependencies/game/table',
    'Move',
    ['{"Play":{"rank":1,"price":{"units":1,"currency":"Dollar"}}}', '{"Pay":"Later"}', '"Leave"', '{"9":"AQI="}'],
  ],
  ['dependencies/game/table', 'Phase', ['"Deal"', '"End"', '3']],
];

/** Gets the codec of the type with the `name` in the `module` of the JSON types. */
async function codecOf(module: string, name: string): Promise<Codec> {
  for (const [folder, codecs] of CODECS) {
    if (module.startsWith(`${folder}/`)) {
      const path: string = `${codecs}${module.slice(folder.length)}`;
      const types: Record<string, unknown> = await import(`../${path}.ts`);
      assert.ok(types[name] !== undefined, `${module} ${name}`);
      return types[name] as Codec;
    }
  }
  return assert.fail(module);
}

/** Gets the JSON that the codecs write for each vector and each of the other values. */
async function samples(): Promise<Sample[]> {
  const samples: Sample[] = [];
  for (const { type, hex } of readVectors()) {
    const dot: number = type.lastIndexOf('.');
    const module: string = `src/${type.slice(0, dot).replaceAll('.', '/')}`;
    const name: string = type === 'renames.NodeRef' ? 'NodeLink' : type.slice(dot + 1);
    const codec: Codec = await codecOf(module, name);
    samples.push({ module, name, json: codec.toJson(codec.decode(bytes(hex))) });
  }
  for (const [module, name, values] of VALUES) {
    const codec: Codec = await codecOf(module, name);
    for (const value of values) {
      const json: string = codec.toJson(codec.decode(codec.encode(codec.fromJson(value))));
      assert.equal(json, value, `${module} ${name}`);
      samples.push({ module, name, json });
    }
  }
  return samples;
}

/**
 * Gets the code of the value that `JSON.parse` gets from the `json` of a value of the `codec`.
 *
 * - It has no unknown fields of a message, which are base-64 text by tag number and aren't in its type.
 */
function literal(codec: Codec, json: string): string {
  const isMessage: boolean = codec.fields?.some((field: FieldInfo): boolean => field.tag !== undefined) ?? false;
  const value: unknown = JSON.parse(json);
  if (!isMessage) {
    return JSON.stringify(value);
  }
  const fields: [string, unknown][] = Object.entries(value as object);
  const isUnknown = ([key]: [string, unknown]): boolean => /^\d+$/.test(key);
  assert.ok(fields.filter(isUnknown).every(([, value]: [string, unknown]): boolean => typeof value === 'string'));
  return JSON.stringify(Object.fromEntries(fields.filter((field: [string, unknown]): boolean => !isUnknown(field))));
}

/** Runs the type checker on the `project`. */
function check(project: string): SpawnSyncReturns<string> {
  const tsc: string = join(PROJECT_DIR, 'node_modules/typescript/bin/tsc');
  return spawnSync(process.execPath, [tsc, '-p', project], { encoding: 'utf8', maxBuffer: 2 ** 28 });
}

/** Gets the module and the name of each type in the folder of the JSON types. */
function jsonTypes(): string[] {
  const types: string[] = [];
  for (const folder of CODECS.keys()) {
    for (const file of readdirSync(join(JSON_DIR, folder), { recursive: true, encoding: 'utf8' })) {
      if (file.endsWith('.ts')) {
        const code: string = readFileSync(join(JSON_DIR, folder, file), 'utf8');
        const module: string = `${folder}/${file.slice(0, -'.ts'.length).replaceAll('\\', '/')}`;
        for (const [, name] of code.matchAll(/^export (?:interface|type) (\w+)/gm)) {
          types.push(`${module} ${name}`);
        }
      }
    }
  }
  return types;
}

test('the JSON of every type has its JSON type', async (context): Promise<void> => {
  const dir: string = mkdtempSync(join(tmpdir(), 'json-types-'));
  context.after((): void => rmSync(dir, { recursive: true }));
  const code: string[] = [];
  for (const [index, { module, name, json }] of (await samples()).entries()) {
    const path: string = JSON.stringify(join(JSON_DIR, `${module}.ts`));
    code.push(`import type { ${name} as Type${index} } from ${path};`);
    code.push(`export const value${index}: Type${index} = ${literal(await codecOf(module, name), json)};`);
  }
  writeFileSync(join(dir, 'values.mts'), code.join('\n'));
  writeFileSync(
    join(dir, 'tsconfig.json'),
    JSON.stringify({ extends: join(JSON_DIR, 'tsconfig.json'), include: ['values.mts'] }),
  );
  const checked: SpawnSyncReturns<string> = check(dir);
  assert.equal(checked.status, 0, checked.stdout);
});

test('every type, field & case has JSON that is checked', async (): Promise<void> => {
  const members: Map<string, Set<string>> = new Map();
  for (const { module, name, json } of await samples()) {
    const key: string = `${module} ${name}`;
    const value: unknown = JSON.parse(json);
    const found: Set<string> = members.get(key) ?? new Set();
    members.set(key, found);
    const names: string[] = typeof value === 'object' ? Object.keys(value ?? {}) : [String(value)];
    names.forEach((name: string): unknown => found.add(name));
  }
  assert.deepEqual([...members.keys()].sort(), jsonTypes().sort());
  for (const [key, found] of members) {
    const [module, name]: string[] = key.split(' ');
    const codec: Codec = await codecOf(module!, name!);
    const names: string[] | undefined = codec.fields?.map((field: FieldInfo): string => field.name);
    for (const member of names ?? codec.cases ?? []) {
      assert.ok(found.has(member.replace(/\W.*/, '')), `${key} ${member}`);
    }
  }
});

test('the JSON types import no code', (): void => {
  for (const type of jsonTypes()) {
    const code: string = readFileSync(join(JSON_DIR, `${type.split(' ')[0]}.ts`), 'utf8');
    for (const line of code.split('\n')) {
      assert.doesNotMatch(line, /^import (?!type )|^export (?!type |interface )|from 'proto-packet'/, type);
    }
  }
});
