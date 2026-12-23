//! Checks any bytes as the JSON of each generated struct, message and variant.

#![no_main]

use libfuzzer_sys::fuzz_target;

/// Checks the `bytes` as the JSON of the `native` type.
///
/// # Note
/// - The native type is the only form that is read from JSON.
/// - A value that is read must read back the same from its own JSON.
/// - A value that is read and can be encoded must decode back the same.
macro_rules! check_type {
    ($bytes:expr, $native:ty, $ref:ty, $view:ty) => {{
        if let Ok(value) = serde_json::from_slice::<$native>($bytes) {
            let name: &str = stringify!($native);
            let json: String = serde_json::to_string(&value).unwrap();
            let read: $native = serde_json::from_str(&json).unwrap();
            assert_eq!(read, value, "{name}: {json}");
            if let Ok(encoded) = value.encode_to_vec() {
                let decoded: $native = <$native>::decode_from_slice(&encoded).unwrap();
                assert_eq!(decoded, value, "{name}: {json}");
            }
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
