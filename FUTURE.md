# Future

## C

- Change an element of a C buf in its bytes, without decoding the whole field to an arena first.
- Add C lists that map the program's data to elements with a callback as they are encoded.
- Read the fields of a C message ref & the variable-size fields of a struct ref inline.
- Generate the C codec of a message with a field past tag 64, which the runtime walks now.
- Read C JSON floats past the exact fast path without `strtod`, like Eisel-Lemire does.
- Add install rules & a pkg-config file to the C runtime.
- Speed up the C `f128` text, which does exact math on big integers of up to 768 limbs.

## C++

- Add asynchronous service calls to C++, like the Rust `Service` trait.
- Add a C++ `View` that the native type, the ref & the buf share, & a `ViewMut` gets with `as_view()`, like the Rust one.
- Let the lists, sets & maps of a C++ builder hold native values, besides builders.
- Build & test the C++ runtime & the generated code with MSVC.

## C#

- Add the read access of a view to the mutable view, like Rust's `as_view`.
- Add lookups by key to the views of maps.
- Add a `ref struct` ref over a span, for encoded bytes on the stack.
- Add the pipeline & the setters of the Rust benchmarks to the C# benchmarks.
- Fuzz the services, the setters & the builders of the C# runtime.
- Publish the C# runtime to NuGet.

## Go

- Add a view interface that the native types, the refs & the bufs share, if the names can't clash.
- Add YAML & other text formats.
- Add generic access to the fields of any message or struct.

## Java

- Add a Netty adapter of the services, like the Jetty one.
- Add asynchronous service calls, with a `CompletableFuture` result.
- Count the buf as a level in the setter of a whole field of a buf, like its element setters.
- Take a list of numbers mapped by a function in a builder, like a list of other values.
- Add an encoded-length pass, so an encoding is written into one array of its size.
- Add setters of the unknown fields of a message.
- Publish the runtime to Maven Central.
- Check the decimals of a collection when it is set, as a decimal field is.

## JavaScript

- Add generic access to the fields of any packet by tag or by name, as for TypeScript.

## Kotlin

- Add `suspend` service calls, for coroutines.
- Count the buf as a level in the setter of a whole field of a buf, like its element setters.
- Take a list of numbers mapped by a function in a builder, like a list of other values.
- Check the decimals of a collection when it is set, as a decimal field is.
- Compare messages & variants field by field instead of by their encoded bytes, like Java.
- Report undocumented members in the KDoc check, once the overrides of the runtime are left out.

## Python

- Mark deprecated types & members with `warnings.deprecated` once Python 3.13 is the minimum.
- Publish the `proto-packet` package to PyPI.
- Write & read the JSON of a `bigint` past 4,300 digits, the limit of `int` text in Python.
- Copy the bytes of the elements a `Buf` doesn't set, as Rust does, in place of decoding them.

## TypeScript

- Add generic access to the fields of any packet by tag or by name.
- Add YAML & the other text forms that Rust has through serde.
- Add fuzz targets of the services & of the setters of a buf, like the Rust ones.
- Fuzz the generated code with its coverage too, which Jazzer.js only instruments in JavaScript.
- Write `f32` values to JSON faster, which takes about 2 µs a value. (ex: the `mesh` benchmark)
- Publish the runtime to npm with each release.
