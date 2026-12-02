# proto-packet-cli

[![Crates.io](https://img.shields.io/crates/v/proto-packet-cli.svg)](https://crates.io/crates/proto-packet-cli)
[![Docs.rs](https://docs.rs/proto-packet-cli/badge.svg)](https://docs.rs/proto-packet-cli)
[![License: MIT](https://img.shields.io/crates/l/proto-packet-cli.svg)](https://opensource.org/licenses/MIT)

This crate provides the ProtoPacket command-line interface, the `packet` command.

```sh
cargo install proto-packet-cli
```

## Commands

| Command                                    | Use                                                                          |
|--------------------------------------------|------------------------------------------------------------------------------|
| `packet compile <source> <target>`         | Compiles the project in the source folder to Rust code in the target folder. |
| `packet gen <file>`                        | Generates the Rust code of a schema file & prints its files.                 |
| `packet check <source>`                    | Checks the project in the source folder & prints its warnings.               |
| `packet breaking <old> <new>`              | Checks the new version of a project for changes that break the old one.      |
| `packet breaking <source> --against <ref>` | Checks the project for changes that break it at the git ref.                 |
| `packet fmt <paths>`                       | Formats the schema files & the schema files of the folders in place.         |
| `packet validate <file>`                   | Validates a schema file & prints its semantic tree.                          |
| `packet parse <file>`                      | Parses a schema file & prints its syntax tree.                               |
| `packet lsp`                               | Runs the language server, which an editor starts for schema files.           |

With `--serde`, `compile` & `gen` also implement serde for the generated types.
With `--deny-warnings`, `compile`, `check` & `gen` fail on any warning, & `compile` writes nothing.
With `--ignore-renames`, `breaking` doesn't report a renamed field or case.
With `--check`, `fmt` changes nothing & fails on any schema file that isn't formatted.

The generated code depends on the [proto-packet](https://crates.io/crates/proto-packet) crate.
The code of a version of the compiler needs the same version of that crate.

The guide to the compiler is at [protopacket.com](https://protopacket.com/schema/compiler).
