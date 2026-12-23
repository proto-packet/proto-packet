//! Checks any bytes as an encoding of each generated struct, message and variant.

#![no_main]

use libfuzzer_sys::fuzz_target;

/// Checks the `bytes` as an encoding of the `native` type.
///
/// # Note
/// - Bytes that aren't valid are rejected by the `ref`, which every other form validates with.
/// - Bytes that are valid are read by the ref, and the native type and the `view` agree on them.
/// - Bytes that are valid are the one encoding of their value, so each form encodes back to them.
macro_rules! check_type {
    ($bytes:expr, $native:ty, $ref:ty, $view:ty) => {{
        if let Ok(encoded) = <$ref>::new($bytes) {
            let name: &str = stringify!($native);
            let value: $native = encoded.decode();
            assert_eq!(value, encoded, "{name}");
            assert_eq!(<$view>::from(&value), <$view>::from(encoded), "{name}");
            assert_eq!(value.encode_to_vec().unwrap(), $bytes, "{name}");
            assert_eq!(encoded.encode_to_vec().unwrap(), $bytes, "{name}");
        }
    }};
}

include!(concat!(env!("OUT_DIR"), "/types.rs"));

fuzz_target!(|bytes: &[u8]| {
    if let [lo, hi, payload @ ..] = bytes {
        let selector: usize = usize::from(u16::from_le_bytes([*lo, *hi]));
        check_types(selector, payload);
    }
});
