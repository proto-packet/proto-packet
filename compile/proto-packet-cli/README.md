# proto-packet-cli

[![Crates.io](https://img.shields.io/crates/v/proto-packet-cli.svg)](https://crates.io/crates/proto-packet-cli)
[![Docs.rs](https://docs.rs/proto-packet-cli/badge.svg)](https://docs.rs/proto-packet-cli)
[![License: MIT](https://img.shields.io/crates/l/proto-packet-cli.svg)](https://opensource.org/licenses/MIT)

This crate provides the ProtoPacket command-line interface, the `packet` command.

```sh
cargo install proto-packet-cli
```

## Commands

| Command                                    | Use                                                                    |
|--------------------------------------------|------------------------------------------------------------------------|
| `packet compile <source> <target>`         | Compiles the project in the source folder to code in the target folder. |
| `packet gen <file>`                        | Generates the code of a schema file and prints its files.              |
| `packet check <source>`                    | Checks the project in the source folder and prints its warnings.       |
| `packet breaking <old> <new>`              | Checks the new version of a project for changes that break the old one. |
| `packet breaking <source> --against <ref>` | Checks the project for changes that break it at the git ref.           |
| `packet fmt <paths>`                       | Formats the schema files and the schema files of the folders in place. |
| `packet validate <file>`                   | Validates a schema file and prints its semantic tree.                  |
| `packet parse <file>`                      | Parses a schema file and prints its syntax tree.                       |
| `packet decode <source> <type> [file]`     | Decodes a value and prints its JSON.                                   |
| `packet encode <source> <type> [file]`     | Encodes the JSON of a value and prints its bytes.                      |
| `packet lsp`                               | Runs the language server, which an editor starts for schema files.     |

## Options

- `--lang` sets the target language for `compile`, `check`, and `gen`. The default is `rust`, and the supported languages are `c`, `cpp`, `csharp`, `go`, `java`, `javascript`, `kotlin`, `python`, `rust`, and `typescript`.
- `--package` sets the root package in Java, Kotlin, and Python, the root namespace in C# and C++, the name prefix in C, the npm package in JavaScript and TypeScript, and the import path of the target folder in Go. Without it, the package is the one in the `packet.yml` file.
- `--root` sets the project root folder for `gen`.
- `--serde` implements serde for generated Rust types, and `--serde-feature` gates those impls behind a Cargo feature.
- `--json-types` generates only the TypeScript types of the JSON, with no codecs and no runtime.
- `--coroutines` generates coroutines for the calls of the C++ and Kotlin services and clients. The `suspend` calls of Kotlin need the `proto-packet-coroutines` library.
- `--deny-warnings` makes `compile`, `check`, and `gen` fail on any warning, and `compile` writes nothing.
- `--ignore-renames` stops `breaking` from reporting a renamed field or case, or a removed or changed sub-service.
- `--check` makes `fmt` change nothing and fail on any schema file that isn't formatted.

## Target Folder

- The target folder holds only generated files, so `compile` removes a file whose schema is gone and fails on a file it didn't write.
- A file or a folder in it whose name starts with a `.` is kept.
- It can have the `__pycache__` folders of Python and the `.DS_Store` files of macOS, which a change removes.
- A file that didn't change keeps its modified time, and `compile` writes nothing if none changed.

## Packages

The `packet.yml` file in the root folder of a project sets the package of its code in each language.

```yaml
packages:
  java: com.example.cards
  kotlin: com.example.cards
```

- The languages are `c`, `cpp`, `csharp`, `go`, `java`, `javascript`, `kotlin`, `python`, and `typescript`.
- `--package` replaces the package of one command, which the projects that depend on this one don't see.

## Rust

The `packet.yml` file also sets the options of the generated Rust code.

```yaml
rust:
  serde: true
  writers: false
```

| Option          | Default | Use                                                                          |
|-----------------|---------|------------------------------------------------------------------------------|
| `serde`         | `false` | Implements serde, like `--serde`.                                            |
| `serde_feature` | none    | Gates the serde impls behind a Cargo feature, like `--serde-feature`.        |
| `writers`       | `true`  | Generates the `Buf`, `Mut`, `ViewMut` and `Builder` of each type.            |

- The writers write encoded data without the native type. A program that only encodes and decodes native types can leave them out, which compiles faster.
- The code of a project with writers needs the writers of its dependencies.

## Dependencies

A `packet.yml` file in the root folder of a project lists the projects it depends on.

```yaml
dependencies:
  - mod: cards
    from:
      path: ../other-project
  - mod: money
    from:
      git: https://github.com/example/schemas
      tag: v1.2.0
      root: money
```

- `mod` is the mod that the types of the dependency are imported from, like `import cards.deck.Card;`.
- `path` is the root folder of the dependency, from the folder of the `packet.yml` file.
- `compile` generates no code of a dependency, whose own code has its types.
- In Rust, its types are in the crate with the name of its `mod`.
- In every other language, its types are under that language's package in its own `packet.yml` file, which it needs.
- `compile --serde` needs the crate of each dependency to be compiled with `--serde` too.
- `breaking` reports no changes of a dependency, which is checked on its own.
- `gen` reads the file when it is given the `--root` folder.

A `git` dependency is fetched with your own `git`, so it has your logins.

- `tag` is the name of a tag, and `rev` is the full hash of a commit. It needs one of them.
- `root` is the root folder of the project in the repository, which is the top folder without it.
- The schema files are fetched once, to `~/.packet/git`. `PACKET_HOME` sets another folder than `~/.packet`.
- A tag that was moved isn't fetched again until its folder is deleted.
- The `path` dependencies of a project from git must be in its repository.
- The language server fetches nothing, so run `packet check` after a new `git` dependency is added.

## Values

`packet decode` prints the JSON of an encoded value, and `packet encode` prints the bytes of its JSON. They read the schema files of the project, so they need no generated code.

```sh
packet decode schema deck.cards.Card card.bin
packet encode schema deck.cards.Card card.json > card.bin
curl https://example.com/cards | packet decode schema '[]deck.cards.Card'
```

- A type has its mod path, and any type of a field can be used. (ex: `map<string, deck.cards.Card>`)
- Without a file, the value is read from the standard input.
- The JSON is the one that the code of every language writes.
- The error of an invalid value has its place. (ex: `[3].rank`)

## JSON Types

`compile --lang typescript --json-types` generates a type for the JSON of each struct, message, enum, and variant. It is for a program that reads and sends JSON without the codecs.

```text
// A shape.
variant Shape {
    Circle: u32 = 1;
    Empty = 2;
}

// A drawing.
message Drawing {
    drawing_id: u64 = 1;
    shapes: []Shape = 2;
}
```

```ts
/** A shape. */
export type Shape = { Circle: number } | 'Empty' | (object & { [tag: number]: string });

/** A drawing. */
export interface Drawing {
  drawing_id?: string;
  shapes?: Shape[];
}
```

Each type is what `JSON.parse` returns for the JSON that the runtimes write.

| Schema                                                                   | JSON type                                                  |
|--------------------------------------------------------------------------|------------------------------------------------------------|
| `bool`                                                                   | `boolean`                                                  |
| Integers up to 32 bits, and probabilities                                | `number`                                                   |
| Wider integers, `bigint`, `fixed`, and `f128`                            | `string`, since a parser would round a number              |
| `f16`, `f32`, and `f64`                                                  | `number`, or `'NaN'`, `'Infinity'`, or `'-Infinity'`       |
| `char`, `string`, and `uuid`                                             | `string`                                                   |
| `date` and `timeofday`                                                   | `string`, in ISO 8601                                      |
| `nanotime`, `microtime`, `millitime`, and `duration`                     | `string`, of the integer                                   |
| `[]u8` and `[N]u8`                                                       | `string`, in base-64                                       |
| Any other list or array, and every set                                   | An array                                                   |
| `map` with a key that is an integer, text, a time, a decimal, or an enum | An object                                                  |
| `map` with any other key                                                 | An array of `[key, value]`                                 |
| An optional field, or a field of a message                               | A property that is left out when it is absent              |
| A struct or a message without fields                                     | An empty object                                            |
| Any other `option`                                                       | `null` when it is absent                                   |
| An `option` of an `option`                                               | An array of zero or one values                             |
| An enum                                                                  | The name of the case, or the tag number of an unknown case |
| A variant                                                                | `{ Case: value }`, or the name of a case without a value   |
| An unknown case of a variant                                             | Its bytes in base-64 by its tag number                     |

- The fields and the cases have their schema names, even when a `typescript.name` renames them.
- An unknown field of a message is a property with its tag number, which isn't in the type.
- A `bigint` of more than 4,300 digits has no JSON.
- A service has no JSON type, so a schema file with only services generates no file.
- The types of a dependency are imported from its package, whose files must be JSON types too.

## Generated Code

Generated code depends on the runtime of the same version. For Rust, that is the [proto-packet](https://crates.io/crates/proto-packet) crate.

The guide to the compiler is at [protopacket.com](https://protopacket.com/schema/compiler).
