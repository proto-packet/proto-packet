# Plugins

This folder holds the ProtoPacket editor plugins.

- `textmate/`: the TextMate bundle with the comments & the brackets of schema files.
- `jetbrains/`: the plugin for the JetBrains IDEs, which starts the language server of `packet`.

The language server does the work of a plugin: it colors, checks, formats & navigates the schema
files. So a plugin only starts it, & a new version of the language only needs a new `packet`.

The plugins aren't built by the root `build.sh`. Run `jetbrains/build.sh` to build & verify the
JetBrains plugin, which the CI also does.
