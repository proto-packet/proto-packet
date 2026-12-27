# proto-packet-gen

This library aids in generating code from ProtoPacket schemas.

It generates C, C++, C#, Go, Java, JavaScript, Kotlin, Python, Rust and TypeScript code, with a
module for each language.

## Features

Each language is a feature, and all of them are on by default. A build that generates the code of one
language compiles only its generator with default features disabled.

```toml
proto-packet-gen = { version = "0.5.0", default-features = false, features = ["rust"] }
```

The features are `c`, `cpp`, `csharp`, `go`, `java`, `javascript`, `kotlin`, `python`, `rust` and
`typescript`, which `javascript` turns on.
