# Contributing

This guide outlines how contributions should be made to the codebase.

## Commits

Each commit is one coherent change. Its message is a tag with one sentence. Example:

```text
[cargo] Added the initial project.
```

There shouldn't be a description.

### Tags

The tag denotes the section of the code base the commit is relevant to.

The project:

- `[cargo]`: the project, typically anything outside the main folders.
- `[compile]`: the compiler, when working on the compiler as a whole.
- `[compile/{feature}]`: the compiler, when working on a specific feature.
- `[compile/{feature}/{lang}]`: the compiler, when working on a language specific feature.
- `[dep]`: the runtime libraries, when working on the runtime libraries as a whole.
- `[dep/{language}]`: the runtime libraries, when working on a specific language.
- `[test]`: the tests, when working on the tests as a whole or the shared test schema.
- `[test/{language}]`: the tests, when working on a specific language.
- `[plugins]`: the editor plugins, when working on the plugins as a whole.
- `[plugins/{editor}]`: the editor plugins, when working on the plugin of a specific editor.

## Builds

`./build.sh` formats, lints, documents & tests everything, & `./build.sh rust go` only builds those
parts: one per language, where `rust` also builds the compiler & runs the end-to-end tests. The CI
runs a job for each part on each pull request & on `master`, & fails if it changes a file, such as
unformatted code or generated code that wasn't regenerated.

Each part needs its tools:

- `rust`, `c` & `csharp`: `jq` & `xxd`, which write the seeds of the fuzz targets.
- `c` & `cpp`: CMake, a compiler, & clang-format & clang-tidy 22. (`CC`, `CLANG_FORMAT`, ...)
- `c` & `cpp`: libcurl & its headers, for the HTTP transport. (ex: `libcurl4-openssl-dev`)
- `c`: libmicrohttpd & its headers, for the HTTP server. (ex: `libmicrohttpd-dev`)
- `cpp`: cpp-httplib, for the HTTP server adapter. (ex: `libcpp-httplib-dev`, `brew install cpp-httplib`)
- `csharp`: the .NET 10 SDK.
- `go`: Go 1.24 or later.
- `java` & `kotlin`: Java 21 or later, in `JAVA_HOME`.
- `javascript` & `typescript`: Node 25 & npm.
- `python`: Python 3.12 or later & `uv`. (`PYTHON`)
