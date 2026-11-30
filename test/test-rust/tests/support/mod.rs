//! The checks the tests of the generated code share.
//!
//! # Note
//! - The checks are macros, since the generated types have their encoding functions of their
//!   own, with no trait in common.

#![allow(dead_code, unused_macros)]

/// Checks that every form of a struct, a message or a variant agrees on the `value`. Gets the
/// encoded bytes.
///
/// # Note
/// - The forms are the native type, the ref, the buf & the view.
/// - Every form encodes to the same bytes, & every one of them writes every byte of it.
/// - The encoding of the `value` is also checked to be its only one.
macro_rules! check_forms {
    ($value:expr, $native:ident, $ref:ident, $buf:ident, $view:ident) => {{
        let value: &$native = $value;
        let bytes: Vec<u8> = encode!(value);
        assert_eq!(
            &$native::decode_from_slice(&bytes).unwrap(),
            value,
            "{value:?}"
        );
        assert_eq!(
            &unsafe { $native::decode_unchecked(&bytes) },
            value,
            "{value:?}"
        );

        let encoded: $ref<'_> = $ref::new(&bytes).unwrap();
        assert_eq!(encoded.as_bytes(), bytes.as_slice(), "{value:?}");
        assert_eq!(*value, encoded, "{value:?}");
        assert_eq!(&encoded.decode(), value, "{value:?}");
        assert_eq!(encode!(&encoded), bytes, "{value:?}");

        #[allow(clippy::unnecessary_fallible_conversions)]
        let buf: $buf = $buf::try_from(value).unwrap();
        assert_eq!(buf.as_bytes(), bytes.as_slice(), "{value:?}");
        assert_eq!(*value, buf, "{value:?}");
        assert_eq!(&buf.decode(), value, "{value:?}");
        assert_eq!($buf::decode_from_slice(&bytes).unwrap(), buf, "{value:?}");
        assert_eq!(encode!(&buf), bytes, "{value:?}");

        assert_eq!($view::from(value), $view::from(encoded), "{value:?}");
        for view in [$view::from(value), $view::from(encoded)] {
            assert_eq!(encode!(&view), bytes, "{value:?}");
            check_every_byte_written!(&view, &bytes);
        }

        check_every_byte_written!(value, &bytes);
        check_every_byte_written!(&encoded, &bytes);
        check_every_byte_written!(&buf, &bytes);
        check_one_encoding!($native, &bytes);
        bytes
    }};
}

/// Encodes the `value` to a new vec, checking that its encoded length is its length.
///
/// # Note
/// - The `value` is evaluated once, so it can be an expression that moves a value.
macro_rules! encode {
    ($value:expr) => {{
        let value = $value;
        let len: usize = value.encoded_len().unwrap();
        let mut bytes: Vec<u8> = vec![0; len];
        assert_eq!(value.encode_to_slice(&mut bytes).unwrap(), len);
        bytes
    }};
}

/// Checks that the `value` encodes to the `bytes` whatever the target holds first, & never
/// past them.
///
/// # Note
/// - A byte an encoder doesn't write keeps what the target held, so targets of zeros, of ones &
///   of a pattern would differ.
macro_rules! check_every_byte_written {
    ($value:expr, $bytes:expr) => {{
        let bytes: &[u8] = $bytes;
        for fill in [0x00, 0xFF, 0xAA] {
            let mut target: Vec<u8> = vec![fill; bytes.len() + 3];
            let len: usize = $value.encode_to_slice(target.as_mut_slice()).unwrap();
            assert_eq!(len, bytes.len(), "fill: {fill:#04X}");
            assert_eq!(&target[..len], bytes, "fill: {fill:#04X}");
            assert_eq!(&target[len..], &[fill; 3], "fill: {fill:#04X}");
        }
    }};
}

/// Checks that every change to the `bytes` of a value of the `native` type is rejected, or is
/// the one encoding of another value.
///
/// # Note
/// - A change is a flipped bit, a shorter encoding or a longer one.
macro_rules! check_one_encoding {
    ($native:ident, $bytes:expr) => {{
        let bytes: &[u8] = $bytes;
        let mut changes: Vec<Vec<u8>> = Vec::default();
        for offset in 0..bytes.len() {
            for bit in 0..8 {
                let mut changed: Vec<u8> = bytes.to_vec();
                changed[offset] ^= 1 << bit;
                changes.push(changed);
            }
            changes.push(bytes[..offset].to_vec());
        }
        changes.push([bytes, &[0]].concat());
        for changed in changes {
            if let Ok(decoded) = $native::decode_from_slice(&changed) {
                assert_eq!(encode!(&decoded), changed, "{decoded:?}");
            }
        }
    }};
}

/// Joins the `parts` of an encoding.
pub fn join(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

/// Gets the little-endian bytes of the `value`.
pub const fn le16(value: u16) -> [u8; 2] {
    value.to_le_bytes()
}

/// Gets the little-endian bytes of the `value`.
pub const fn le32(value: u32) -> [u8; 4] {
    value.to_le_bytes()
}

/// The bytes of the `uuid` used by the tests, in the order of its string form.
pub const UUID_BYTES: [u8; 16] = [
    0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF,
];

/// Gets the `uuid` used by the tests, with the string form `00112233-4455-6677-8899-aabbccddeeff`.
pub const fn uuid() -> proto_packet::types::Uuid {
    proto_packet::types::Uuid::from_bytes(UUID_BYTES)
}
