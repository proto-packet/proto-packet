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
| `packet lsp`                               | Runs the language server, which an editor starts for schema files.     |

## Options

- `--lang` sets the target language for `compile`, `check`, and `gen`. The default is `rust`, and the supported languages are `c`, `cpp`, `csharp`, `go`, `java`, `javascript`, `kotlin`, `python`, `rust`, and `typescript`.
- `--package` sets the root package in Java, Kotlin, and Python, the root namespace in C# and C++, the name prefix in C, the npm package in JavaScript and TypeScript, and the import path of the target folder in Go. Without it, the package is the one in the `packet.yml` file.
- `--root` sets the project root folder for `gen`.
- `--serde` implements serde for generated Rust types, and `--serde-feature` gates those impls behind a Cargo feature.
- `--deny-warnings` makes `compile`, `check`, and `gen` fail on any warning, and `compile` writes nothing.
- `--ignore-renames` stops `breaking` from reporting a renamed field or case.
- `--check` makes `fmt` change nothing and fail on any schema file that isn't formatted.

## Packages

The `packet.yml` file in the root folder of a project sets the package of its code in each language.

```yaml
packages:
  java: com.example.cards
  kotlin: com.example.cards
```

- The languages are `c`, `cpp`, `csharp`, `go`, `java`, `javascript`, `kotlin`, `python`, and `typescript`.
- `--package` replaces the package of one command, which the projects that depend on this one don't see.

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

## Generated Code

Generated code depends on the runtime of the same version. For Rust, that is the [proto-packet](https://crates.io/crates/proto-packet) crate.

The guide to the compiler is at [protopacket.com](https://protopacket.com/schema/compiler).
