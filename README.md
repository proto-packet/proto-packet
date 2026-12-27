# ProtoPacket

ProtoPacket is a language-neutral serialization framework.

The guide is at [protopacket.com](https://protopacket.com).

## Languages

The compiler is the `packet` command. It generates C, C++, C#, Go, Java, JavaScript, Kotlin,
Python, Rust and TypeScript code, and the code of each language depends on its runtime in `dep/`.

```sh
cargo install proto-packet-cli
packet compile --lang java --package com.example.model schema model/src/main/java
```

- `--lang` is the language, which is `rust` without it.
- `--package` is the root package in Java, Kotlin and Python, the root namespace in C# and C++, the
  prefix of the names in C, the npm package in JavaScript and TypeScript, and the import path of the
  target folder in Go, which needs it.
- `--json-types` generates only the TypeScript types of the JSON, with no codecs and no runtime.
  (see the README of `proto-packet-cli`)
- Only the Rust runtime is published yet, as the `proto-packet` crate. The README of every other runtime
  says how to install it from this repository.
- The version of a runtime must be the compiler's.

In Rust, a build script can compile the schemas instead, so the generated code isn't checked in. (see
the README of `proto-packet-build`)

## Dependencies

A project can use the types of another project. The `packet.yml` file in its root folder lists each
dependency, with the mod it is mounted on and where it is.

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

A schema file then imports its types from that mod. (ex: `import cards.deck.Card;`)

- A `git` dependency has a `tag` or a `rev`, and is fetched once. (see the README of `proto-packet-cli`)
- Each project is compiled on its own, so its code links to the code of its dependencies.
- You add that code to your build yourself, since the compiler writes no build files.
- A project only imports from the dependencies it lists, not from theirs.

In Rust, the crate of a dependency has the name of its mod. (ex: `::cards::deck::Card`) You add the
crate to your `Cargo.toml`, and can rename it there. The code doesn't compile with a crate whose
types are stored in another way.

```toml
[dependencies]
cards = { package = "other-project", version = "1.2.0" }
```

In every other language, the types of a dependency are under the package that its own `packet.yml`
sets. Code compiled against another version of a dependency fails to compile (C, C++, Rust) or fails
to load (C#, Go, Java, JavaScript, Kotlin, Python, TypeScript).

```yaml
packages:
  java: com.example.cards
  typescript: "@example/cards"
```

## Folders

- `compile/`: the compiler, with the `packet` command in `proto-packet-cli`.
- `dep/`: the runtimes, with the `proto-packet` crate in `dep-rust/`.
- `test/`: the end-to-end tests and the benchmarks.
- `plugins/`: the editor plugins, which start the language server of the `packet` command.

## License

ProtoPacket is under the MIT license. (see `LICENSE`)
