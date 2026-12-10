# JetBrains Plugin

This plugin adds ProtoPacket schema files to the JetBrains IDEs, such as RustRover.

The plugin starts the language server of the `packet` compiler for the `.pps` files, & the
language server does the rest. So a new version of the language only needs a new `packet`, & the
plugin stays as it is.

- It colors the keywords, the comments, the strings, the numbers & the names by what they are.
- It shows the errors & the warnings of a schema file & of its project as it is edited.
- It formats a schema file with `Code | Reformat Code`, outlines it in the structure view, & folds
  its bodies, its runs of comments & its imports.
- It goes to the declaration of a type with `Navigate | Declaration`, shows the declaration when a
  type name is hovered, finds the usages of a type, & renames a type in its whole project.
- It completes the names of types & imports, renames a field, a case or a call, fixes an unknown
  type, an unused import or a missing tag number with `Show Context Actions`, organizes the imports
  of a file, & finds a type or a member with `Navigate | Symbol`.
- It strikes through the names of deprecated types, & shows the layout of a struct on hover.
- It shows the docs of a built-in type, a keyword or a config name on hover, completes the keywords
  & the config names, & highlights the names of the type at the cursor.
- It gives the schema files the ProtoPacket icon, & creates one with
  `File | New | ProtoPacket Schema File`, whose name is a mod name.

The TextMate bundle in `../textmate` gives the IDE the comments & the brackets of the files.

## Requirements

- An IDE from version 2026.3.1 that has the language server support. The open source builds of
  IntelliJ IDEA & Android Studio don't.
- The `packet` compiler on the `PATH`, or in `~/.cargo/bin`. Install it with
  `cargo install proto-packet-cli`, & update it the same way. Its path can also be set in
  `Settings | Languages & Frameworks | ProtoPacket`. Without it, the plugin says how to install it
  when a schema file is opened.

## Build

Run `build.sh` to build the plugin & verify it against an installed IDE. It takes the path of the
IDE, which is `/Applications/RustRover.app` by default, & it runs Gradle with the Java inside that
IDE. The plugin is written to `build/distributions`.

Without the IDE, as in the CI, Gradle downloads a RustRover to build & verify against, with the
Java of `JAVA_HOME`, which is Java 25 or later like the IDE's.

## Install

Choose the zip file of the plugin in `Settings | Plugins | Install Plugin from Disk`.

## Publish

The plugin is published to the JetBrains Marketplace by hand, with a token of the Marketplace & a
certificate that signs it. Their values are in the environment:

- `CERTIFICATE_CHAIN`: the certificate chain, in PEM.
- `PRIVATE_KEY` & `PRIVATE_KEY_PASSWORD`: the private key of the certificate, in PEM, & its
  password.
- `PUBLISH_TOKEN`: a token of the Marketplace account, from its profile.

Then raise the `version` in `build.gradle.kts`, & run `./gradlew signPlugin publishPlugin`. The
first version is uploaded on the website of the Marketplace instead, which then reviews it.

## Files

- `src/main/resources/META-INF/plugin.xml`: the plugin's description & its extensions.
- `SchemaBundleProvider`: gives the IDE the TextMate bundle.
- `SchemaLspProvider` & `SchemaLspDescriptor`: start `packet lsp` when a schema file is opened.
- `SchemaCompiler` & `SchemaNotifications`: find the compiler, or say how to install it.
- `SchemaSettings` & `SchemaConfigurable`: the path of the compiler, & its settings page.
- `SchemaIcons` & `SchemaFileIconProvider`: the icon of the schema files.
- `NewSchemaFileAction`: creates a schema file from the template in `fileTemplates/internal`.
- `SchemaLspCustomization` & `SchemaFormattingSupport`: format the schema files with the language
  server, not the plain formatter the IDE has for a TextMate bundle.
- `SchemaSemanticTokensSupport`: the color of each standard kind of semantic token.
