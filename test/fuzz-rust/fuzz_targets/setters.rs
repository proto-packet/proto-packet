//! Checks the field setters of each generated buf with the fields of any two encodings.

#![no_main]

use libfuzzer_sys::fuzz_target;

/// Checks the setters of the `buf` of the `native` type with the `first` & the `second` bytes.
///
/// # Note
/// - Each field of the first encoding is set to the field of the second one, then set back.
/// - A field that is set leaves a valid encoding that reads back the value.
/// - A field that is set back leaves the bytes the buf had at first.
/// - A setter that fails leaves the bytes as they were.
/// - A getter is called on a reference, since `min` on a value is the `min` of `Ord`.
macro_rules! check_setters {
    (
        $first:expr,
        $second:expr,
        $native:ty,
        $ref:ty,
        $buf:ty,
        [$($set:ident($get:ident)),*],
        [$($try_set:ident($try_get:ident)),*]
    ) => {{
        if let (Ok(first), Ok(second)) = (<$ref>::new($first), <$ref>::new($second)) {
            let from: &$native = &first.decode();
            let to: &$native = &second.decode();
            $(
                let name: &str = concat!(stringify!($native), "::", stringify!($set));
                let mut buf: $buf = first.to_buf();
                buf.$set(to.$get());
                let after: &$native = &<$ref>::new(buf.as_bytes()).expect(name).decode();
                assert_eq!(after.$get(), to.$get(), "{name}");
                buf.$set(from.$get());
                assert_eq!(buf.as_bytes(), $first, "{name}");
            )*
            $(
                let name: &str = concat!(stringify!($native), "::", stringify!($try_set));
                let mut buf: $buf = first.to_buf();
                if buf.$try_set(to.$try_get()).is_ok() {
                    let after: &$native = &<$ref>::new(buf.as_bytes()).expect(name).decode();
                    assert_eq!(after.$try_get(), to.$try_get(), "{name}");
                    buf.$try_set(from.$try_get()).expect(name);
                }
                assert_eq!(buf.as_bytes(), $first, "{name}");
            )*
        }
    }};
}

include!(concat!(env!("OUT_DIR"), "/setters.rs"));

// The first byte is the length of the first encoding, & the second encoding is the rest.
fuzz_target!(|bytes: &[u8]| {
    if let Some((len, bytes)) = bytes.split_first() {
        let (first, second): (&[u8], &[u8]) = bytes.split_at(bytes.len().min(usize::from(*len)));
        check_setters(first, second);
    }
});
