# Future

## Type System

- Add support for f16 and f128 values.
- Add a fixed-point floating point value.
- Add support for p8, p16, and p32 probability values.
- Add a big integer value.

## Go

- Add services, with a handler interface & binary dispatch.
- Add zero-copy views of encoded values, like the Rust `Ref`, `Buf` & `Mut` forms.
- Add builders that encode a value without its native type.
- Read a struct from a JSON array of its fields, like the Rust runtime does.
- Add YAML & other text formats.
- Add generic access to the fields of any message or struct.

## Python

- Add services.
- Add zero-copy views of encoded packets. (`Ref`, `Buf` & `Mut` in Rust)
- Add builders.
- Mark deprecated types & members with `warnings.deprecated` once Python 3.13 is the minimum.
- Count levels only for the types that can run out of them.
- Publish the `proto-packet` package to PyPI.
