# Future

## C

- Change an element of a C buf in its bytes, without decoding the whole field to an arena first.
- Add C lists that map the program's data to elements with a callback as they are encoded.
- Read the fields of a C message ref & the variable-size fields of a struct ref inline.
- Read C JSON floats past the exact fast path without `strtod`, like Eisel-Lemire does.
- Speed up the C `f128` text, which does exact math on big integers of up to 768 limbs.

## C++

- Add asynchronous service calls to C++, like the Rust `Service` trait.
- Build & test the C++ runtime & the generated code with MSVC.

## C#

- Add a `ref struct` ref over a span, for encoded bytes on the stack.
- Add the pipeline & the setters of the Rust benchmarks to the C# benchmarks.
- Fuzz the services, the setters & the builders of the C# runtime.
- Publish the C# runtime to NuGet.

## Dependencies

- Add dependencies to C, C++, C#, Go, Java, JavaScript, Kotlin, Python and TypeScript.
- Copy lists of plain structs that hold a struct of a dependency, which are read one by one.
- Accept an empty list of a dependency's structs at the last nested level, as one project does.
- Check the open files again in an editor once `packet check` fetched a dependency.

## Go

- Add YAML & other text formats.
- Add generic access to the fields of any message or struct.

## Java

- Add a Netty adapter of the services, like the Jetty one.
- Add asynchronous service calls, with a `CompletableFuture` result.
- Take a list of numbers mapped by a function in a builder, like a list of other values.
- Add an encoded-length pass, so an encoding is written into one array of its size.
- Add setters of the unknown fields of a message.
- Publish the runtime to Maven Central.

## JavaScript

- Add generic access to the fields of any packet by tag or by name, as for TypeScript.

## Kotlin

- Add `suspend` service calls, for coroutines.
- Take a list of numbers mapped by a function in a builder, like a list of other values.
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
