# VS Code Extension

This extension adds ProtoPacket schema files to VS Code.

The extension starts the language server of the `packet` compiler for the `.pps` files, & the
language server does the rest. So a new version of the language only needs a new `packet`, & the
extension stays as it is.

- It colors the keywords, the comments, the strings, the numbers & the names by what they are.
- It shows the errors & the warnings of a schema file & of its project as it is edited.
- It formats a schema file with `Format Document`, outlines it, & folds its bodies & comments.
- It goes to the declaration of a type, shows it on hover, finds its references & renames it.
- It shows the docs of a built-in type, a keyword or a config name on hover.
- It completes the names of types, imports & configs, & the keywords, & fixes errors with
  `Quick Fix`.

The TextMate bundle in `../textmate` gives VS Code the comments, the brackets & the colors of the
comments, the strings & the numbers before the language server starts.

## Requirements

- VS Code from version 1.91.
- The `packet` compiler on the `PATH`, or in `~/.cargo/bin`. Install it with
  `cargo install proto-packet-cli`, & update it the same way. Its path can also be set in the
  `protoPacket.compilerPath` setting. Without it, the extension says how to install it.

`ProtoPacket: Restart Language Server` restarts the server, such as after an update of `packet`.

## Build

Run `build.sh` to check, bundle & package the extension, with Node & npm. It copies the TextMate
bundle & the license into this folder, & writes the extension to `build/proto-packet.vsix`.

## Install

Run `code --install-extension build/proto-packet.vsix`, or choose the file in
`Extensions | ... | Install from VSIX`.

## Files

- `package.json`: the extension's language, grammar, command & setting.
- `src/extension.ts`: finds the compiler & starts `packet lsp`, which `out/extension.js` bundles.
- `icons/`: the icon of the schema files.
