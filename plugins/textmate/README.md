# TextMate Bundle

This bundle holds what an editor needs of ProtoPacket schema files before the language server
colors them.

It has the layout of a VS Code extension, which JetBrains IDEs read. The VS Code extension in
`../vscode` ships its configuration and its grammar.

- `package.json`: the language and its file extension.
- `language-configuration.json`: the comments and the brackets.
- `syntaxes/pps.tmLanguage.json`: the grammar of the comments, the strings and the numbers.

The grammar has no keywords. The language server colors the keywords and the names, with its
semantic tokens, so a new keyword of the language needs no change of the bundle.
