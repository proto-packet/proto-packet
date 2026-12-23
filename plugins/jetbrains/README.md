# JetBrains Plugin

This plugin adds ProtoPacket schema files to the JetBrains IDEs, such as RustRover.

The plugin starts the language server of the `packet` compiler for the `.pps` files, and the
language server does the rest. So a new version of the language only needs a new `packet`, and the
plugin stays as it is.

- It colors the keywords, the comments, the strings, the numbers and the names by what they are.
- It shows the errors and the warnings of a schema file and of its project as it is edited.
- It formats a schema file with `Code | Reformat Code`, outlines it in the structure view, and folds
  its bodies, its runs of comments and its imports.
- It goes to the declaration of a type with `Navigate | Declaration`, shows the declaration when a
  type name is hovered, finds the usages of a type, and renames a type in its whole project.
- It completes the names of types and imports, renames a field, a case, a call or a sub-service,
  fixes an unknown type, an unused import or a missing tag number with `Show Context Actions`,
  organizes the imports of a file, and finds a type or a member with `Navigate | Symbol`.
- It strikes through the names of deprecated types, and shows the layout of a struct on hover.
- It shows the docs of a built-in type, a keyword or a config name on hover, completes the keywords
  and the config names, and highlights the names of the type at the cursor.
- It gives the schema files the ProtoPacket icon, and creates one with
  `File | New | ProtoPacket Schema File`, whose name is a mod name.

The TextMate bundle in `../textmate` gives the IDE the comments and the brackets of the files.

## Requirements

- An IDE from version 2026.3.1 that has the language server support. The open source builds of
  IntelliJ IDEA and Android Studio don't.
- The `packet` compiler on the `PATH`, or in `~/.cargo/bin`. Install it with
  `cargo install proto-packet-cli`, and update it the same way. Its path can also be set in
  `Settings | Languages & Frameworks | ProtoPacket`. Without it, the plugin says how to install it
  when a schema file is opened.

## Build

Run `build.sh` to build the plugin and verify it against an installed IDE. It takes the path of the
IDE, which is `/Applications/RustRover.app` by default, and it runs Gradle with the Java inside that
IDE. The plugin is written to `build/distributions`.

Without the IDE, as in the CI, Gradle downloads a RustRover to build and verify against, with the
Java of `JAVA_HOME`, which is Java 25 or later like the IDE's.

## Install

Choose the zip file of the plugin in `Settings | Plugins | Install Plugin from Disk`.

## Publish

The plugin is published to the JetBrains Marketplace by hand, with a token of the Marketplace and a
certificate that signs it. Their values are in the environment:

- `CERTIFICATE_CHAIN`: the certificate chain, in PEM.
- `PRIVATE_KEY` and `PRIVATE_KEY_PASSWORD`: the private key of the certificate, in PEM, and its
  password.
- `PUBLISH_TOKEN`: a token of the Marketplace account, from its profile.

Then raise the `version` in `build.gradle.kts`, and run `./gradlew signPlugin publishPlugin`. The
first version is uploaded on the website of the Marketplace instead, which then reviews it.

## Files

- `src/main/resources/META-INF/plugin.xml`: the plugin's description and its extensions.
- `SchemaBundleProvider`: gives the IDE the TextMate bundle.
- `SchemaLspProvider` and `SchemaLspDescriptor`: start `packet lsp` when a schema file is opened.
- `SchemaCompiler` and `SchemaNotifications`: find the compiler, or say how to install it.
- `SchemaSettings` and `SchemaConfigurable`: the path of the compiler, and its settings page.
- `SchemaIcons` and `SchemaFileIconProvider`: the icon of the schema files.
- `NewSchemaFileAction`: creates a schema file from the template in `fileTemplates/internal`.
- `SchemaLspCustomization` and `SchemaFormattingSupport`: format the schema files with the language
  server, not the plain formatter the IDE has for a TextMate bundle.
- `SchemaSemanticTokensSupport`: the color of each standard kind of semantic token.
