# Future

## Type System

- Add generic structs, messages and variants.

## C

- Change an element of a C buf in its bytes, without decoding the whole field to an arena first.
- Add C lists that map the program's data to elements with a callback as they are encoded.
- Read C JSON floats past the exact fast path without `strtod`, like Eisel-Lemire does.
- Speed up the C `f128` text, which does exact math on big integers of up to 768 limbs.

## C++

- Make the asynchronous calls of the C++ HTTP transport with the multi interface of libcurl, without a thread for each.

## C#

- Add a `ref struct` ref over a span, for encoded bytes on the stack.
- Add the pipeline and the setters of the Rust benchmarks to the C# benchmarks.
- Publish the C# runtime to NuGet.

## Go

- Add YAML and other text formats.
- Add the pipeline and the setters of the Rust benchmarks to the Go benchmarks.

## Java

- Add a Netty adapter of the services, like the Jetty one.
- Take a list of numbers mapped by a function in a builder, like a list of other values.
- Add setters of the unknown fields of a message.
- Add the pipeline and the setters of the Rust benchmarks to the Java benchmarks.
- Publish the runtime to Maven Central.

## Kotlin

- Take a list of numbers mapped by a function in a builder, like a list of other values.
- Compare messages and variants field by field instead of by their encoded bytes, like Java.
- Report undocumented members in the KDoc check, once the overrides of the runtime are left out.

## Python

- Mark deprecated types and members with `warnings.deprecated` once Python 3.13 is the minimum.
- Publish the `proto-packet` package to PyPI.
- Write and read the JSON of a `bigint` past 4,300 digits, the limit of `int` text in Python.
- Copy the bytes of the elements a `Buf` doesn't set, as Rust does, in place of decoding them.

## TypeScript

- Add YAML and the other text forms that Rust has through serde.
- Fuzz the generated code with its coverage too, which Jazzer.js only instruments in JavaScript.
- Write `f32` values to JSON faster, which takes about 2 µs a value. (ex: the `mesh` benchmark)
- Publish the runtime to npm with each release.
