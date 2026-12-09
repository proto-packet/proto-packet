# Future

## Type System

- Add support for f16 and f128 values.
- Add a fixed-point floating point value.
- Add support for p8, p16, and p32 probability values.
- Add a big integer value.

## C

- Add an HTTP server adapter for C services.
- Add zero-copy views of encoded values in C.
- Add builders that encode C values in place.
- Generate straight-line encoders & decoders for C, for speed.
- Write C floats with a shortest round-trip algorithm instead of `printf` & `strtod`.
- Fuzz the C decoder & JSON reader.
- Add install rules & a pkg-config file to the C runtime.
- Add the docs of a C variant case without a value, which only the type's schema block has now.

## C++

- Add an adapter of `proto_packet::handle_http` for a C++ HTTP server.
- Add asynchronous service calls to C++, like the Rust `Service` trait.
- Add views & builders that read & write the encoded bytes in place.
- Mark the deprecated types & members with `[[deprecated]]`, without warnings in the generated code.
- Validate the `--package` of C++ as a namespace.
- Count the levels only of the types that can run out of them.
- Compare messages & variants without encoding them.
- Fill a boxed array of enums with the first case by default.
- Support the compilers without `__int128`. (ex: MSVC)
- Fix the false `-Wmaybe-uninitialized` warnings of GCC with `-O2` & the sanitizers.
- Fix a variant whose default case boxes a type that its declaration header only declares.

## C#

- Add a package that maps the service router to ASP.NET Core endpoints.
- Let a server log the exceptions that the service router answers with a 500.
- Add zero-copy views of encoded values.
- Add builders that encode a value as it is built.
- Mark the deprecated types, fields & cases with `[Obsolete]`.
- Reject an `Unrecognized` variant case whose tag number is of a known case.
- Add benchmarks & fuzzing of the C# runtime.
- Publish the C# runtime to NuGet.

## Go

- Add a default body limit to the HTTP handler of a service, like axum's.
- Add zero-copy views of encoded values, like the Rust `Ref`, `Buf` & `Mut` forms.
- Add builders that encode a value without its native type.
- Read a struct from a JSON array of its fields, like the Rust runtime does.
- Add YAML & other text formats.
- Add generic access to the fields of any message or struct.

## Java

- Add service adapters for HTTP servers other than the JDK's, like Jetty or Netty.
- Add asynchronous service calls, with a `CompletableFuture` result.
- Add zero-copy views & builders, like the `Ref`, `Buf` & `View` forms of the Rust code.
- Read the JSON array form of a struct.
- Generate code that google-java-format leaves as it is, so no build step formats it.
- Add an encoded-length pass, so an encoding is written into one array of its size.
- Compare messages field by field instead of by their encoded bytes.
- Add setters of the unknown fields of a message.
- Publish the runtime to Maven Central.

## JavaScript

- Add views, builders & generic access, as for TypeScript.

## Kotlin

- Add `suspend` service calls, for coroutines.
- Add a Ktor adapter for the services.
- Add zero-copy views & builders, like the `Ref`, `Buf` & `View` forms of the Rust code.
- Read the JSON array form of a struct.
- Check the KDoc of the generated code, like the javadoc check of the Java code.
- Add `G_` name-conflict cases for Kotlin to `test/errors`.

## Python

- Add zero-copy views of encoded packets. (`Ref`, `Buf` & `Mut` in Rust)
- Add builders.
- Mark deprecated types & members with `warnings.deprecated` once Python 3.13 is the minimum.
- Count levels only for the types that can run out of them.
- Limit the size of a request body in `asgi_app`, like axum's default limit in Rust.
- Publish the `proto-packet` package to PyPI.

## TypeScript

- Add an adapter that serves the fetch handler of a service with Node's `http` server.
- Add zero-copy views of encoded bytes, like the Rust `Ref`, `Buf` & `Mut` forms.
- Add builders that write a value straight to bytes.
- Add generic access to the fields of any packet by tag or by name.
- Add YAML & the other text forms that Rust has through serde.
- Add benchmarks & fuzz targets for the runtime.
- Break type annotations wider than 120 characters like Prettier. (ex: a `Map` of long names)
- Publish the runtime to npm with each release.
