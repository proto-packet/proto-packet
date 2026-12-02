# JetBrains Plugin

This plugin adds ProtoPacket schema files to the JetBrains IDEs, such as RustRover.

The plugin starts the language server of the `packet` compiler for the `.pps` files, & the
language server does the rest. So a new version of the language only needs a new `packet`, & the
plugin stays as it is.

- It colors the keywords, the comments, the strings, the numbers & the names by what they are.
- It shows the errors & the warnings of a schema file & of its project as it is edited.
- It formats a schema file with `Code | Reformat Code`, & outlines it in the structure view.
- It goes to the declaration of a type with `Navigate | Declaration`, shows the declaration when a
  type name is hovered, finds the usages of a type, & renames a type in its whole project.
- It completes the names of types & imports, renames a field, a case or a call, fixes an unknown
  type, an unused import or a missing tag number with `Show Context Actions`, organizes the imports
  of a file, & finds a type or a member with `Navigate | Symbol`.
- It strikes through the names of deprecated types, & shows the layout of a struct on hover.

The TextMate bundle in `../textmate` gives the IDE the comments & the brackets of the files.

## Requirements

- An IDE from version 2026.3.1 that has the language server support. The open source builds of
  IntelliJ IDEA & Android Studio don't.
- The `packet` compiler on the `PATH`, or in `~/.cargo/bin`. Install it with
  `cargo install proto-packet-cli`, & update it the same way.

## Build

Run `build.sh` to build the plugin & verify it against an installed IDE. It takes the path of the
IDE, which is `/Applications/RustRover.app` by default, & it runs Gradle with the Java inside that
IDE. The plugin is written to `build/distributions`.

Without the `ide` property, Gradle downloads a RustRover to build against. (ex:
`./gradlew buildPlugin`)

## Install

Choose the zip file of the plugin in `Settings | Plugins | Install Plugin from Disk`.

## Files

- `src/main/resources/META-INF/plugin.xml`: the plugin's description & its extensions.
- `SchemaBundleProvider`: gives the IDE the TextMate bundle.
- `SchemaLspProvider` & `SchemaLspDescriptor`: start `packet lsp` when a schema file is opened.
- `SchemaLspCustomization` & `SchemaFormattingSupport`: format the schema files with the language
  server, not the plain formatter the IDE has for a TextMate bundle.
- `SchemaSemanticTokensSupport`: the color of each standard kind of semantic token.
