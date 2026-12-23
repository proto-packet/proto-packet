# Plugins

This folder holds the ProtoPacket editor plugins.

- `textmate/`: the TextMate bundle with the comments and the brackets of schema files.
- `jetbrains/`: the plugin for the JetBrains IDEs, which starts the language server of `packet`.
- `vscode/`: the extension for VS Code, which starts it too and ships the TextMate bundle.

The language server does the work of a plugin: it colors, checks, formats and navigates the schema
files. So a plugin only starts it, and a new version of the language only needs a new `packet`.

The plugins aren't built by the root `build.sh`, but the CI builds them. Run `jetbrains/build.sh`
to build and verify the JetBrains plugin, and `vscode/build.sh` to build the VS Code extension.

## Other Editors

An editor with a language client of its own runs `packet lsp` for the `.pps` files with no plugin.

Neovim, from version 0.11, in `init.lua`:

```lua
vim.filetype.add({ extension = { pps = 'pps' } })
vim.lsp.config('packet', {
  cmd = { 'packet', 'lsp' },
  filetypes = { 'pps' },
  root_markers = { '.git' },
})
vim.lsp.enable('packet')
vim.api.nvim_create_autocmd('FileType', {
  pattern = 'pps',
  callback = function()
    vim.bo.commentstring = '// %s'
  end,
})
```

Helix, in `languages.toml`. Helix colors a file only with a tree-sitter grammar, which the schema
files don't have yet, so it checks, formats and navigates them without colors.

```toml
[[language]]
name = "pps"
scope = "source.pps"
file-types = ["pps"]
comment-token = "//"
indent = { tab-width = 4, unit = "    " }
language-servers = ["packet"]

[language-server.packet]
command = "packet"
args = ["lsp"]
```
