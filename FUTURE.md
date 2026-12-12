# Future

## C

- Add setters of the elements of lists, sets, maps & arrays to C bufs.
- Add a C form like the Rust `ViewMut`, which sets the fields of a struct's C value or of its mut.
- Add C lists that map the program's data to elements with a callback as they are encoded.
- Read the fields of a C message ref & the variable-size fields of a struct ref inline.
- Generate the C codec of a message with a field past tag 64, which the runtime walks now.
- Read C JSON floats past the exact fast path without `strtod`, like Eisel-Lemire does.
- Fuzz the C decoder & JSON reader.
- Add install rules & a pkg-config file to the C runtime.
- Speed up the C `f128` text, which does exact math on big integers of up to 768 limbs.

## C++

- Add asynchronous service calls to C++, like the Rust `Service` trait.
- Add setters of the elements of a list, an array & a map of a C++ buf, like the Rust `set_<f>_at`.
- Add a C++ `ViewMut` of a struct, like the Rust one.
- Add a C++ `View` that the native type, the ref & the buf share, like the Rust one.
- Let the lists, sets & maps of a C++ builder hold native values, besides builders.
- Build & test the C++ runtime & the generated code with MSVC.

## C#

- Add setters of the elements of the lists, sets & maps of a buffer.
- Add a mutable view, which a native value, a buffer & a mutable ref share.
- Add lookups by key to the views of maps.
- Add a `ref struct` ref over a span, for encoded bytes on the stack.
- Add benchmarks & fuzzing of the C# runtime.
- Publish the C# runtime to NuGet.

## Go

- Add setters of an element of a list & an entry of a map to the bufs, like the Rust `set_<f>_at`.
- Add a `ViewMut` of a struct, which sets a field of the native value, the buf or the mut alike.
- Add a view interface that the native types, the refs & the bufs share, if the names can't clash.
- Add YAML & other text formats.
- Add generic access to the fields of any message or struct.

## Java

- Add a Netty adapter of the services, like the Jetty one.
- Add asynchronous service calls, with a `CompletableFuture` result.
- Add setters of the elements of a list & the entries of a map to the bufs, like Rust's `set_x_at`.
- Add a mutable view of any form, like Rust's `ViewMut`.
- Take a list of numbers mapped by a function in a builder, like a list of other values.
- Add an encoded-length pass, so an encoding is written into one array of its size.
- Add setters of the unknown fields of a message.
- Publish the runtime to Maven Central.
- Check the decimals of a collection when it is set, as a decimal field is.

## JavaScript

- Add generic access, element setters & `ViewMut`, as for TypeScript.

## Kotlin

- Add `suspend` service calls, for coroutines.
- Add setters of the elements of a list & the entries of a map to the bufs, like Rust's `set_x_at`.
- Add a mutable view of any form, like Rust's `ViewMut`.
- Take a list of numbers mapped by a function in a builder, like a list of other values.
- Check the decimals of a collection when it is set, as a decimal field is.
- Compare messages & variants field by field instead of by their encoded bytes, like Java.
- Report undocumented members in the KDoc check, once the overrides of the runtime are left out.

## Python

- Add setters of the elements of a list, a set & a map of a `Buf`.
- Add a `ViewMut` protocol of the setters that a `Mut` & a `Buf` share.
- Mark deprecated types & members with `warnings.deprecated` once Python 3.13 is the minimum.
- Publish the `proto-packet` package to PyPI.
- Write & read the JSON of a `bigint` past 4,300 digits, the limit of `int` text in Python.

## TypeScript

- Add setters of the elements of a buf's lists & the entries of its maps, like Rust's `set_<f>_at`.
- Add a `ViewMut` of a struct, whose fixed-size fields a native value & a mut both set.
- Add generic access to the fields of any packet by tag or by name.
- Add YAML & the other text forms that Rust has through serde.
- Add benchmarks & fuzz targets for the runtime.
- Publish the runtime to npm with each release.
