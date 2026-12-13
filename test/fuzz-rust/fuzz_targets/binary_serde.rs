//! Checks CBOR and postcard serde round-trips for generated types.

#![no_main]

use libfuzzer_sys::fuzz_target;

/// Checks `bytes` as CBOR, postcard, and ProtoPacket encodings of `native`.
macro_rules! check_type {
    ($bytes:expr, $native:ty, $ref:ty, $view:ty) => {{
        let name: &str = stringify!($native);
        if let Ok(value) = ciborium::from_reader::<$native, _>($bytes) {
            let mut cbor: Vec<u8> = Vec::default();
            ciborium::into_writer(&value, &mut cbor).unwrap();
            let read: $native = ciborium::from_reader(cbor.as_slice()).unwrap();
            assert_eq!(read, value, "{name}: cbor");

            let postcard: Vec<u8> = postcard::to_stdvec(&value).unwrap();
            let read: $native = postcard::from_bytes(postcard.as_slice()).unwrap();
            assert_eq!(read, value, "{name}: postcard");

            if let Ok(encoded) = value.encode_to_vec() {
                let decoded: $native = <$native>::decode_from_slice(&encoded).unwrap();
                assert_eq!(decoded, value, "{name}: binary");
            }
        }
        if let Ok(value) = postcard::from_bytes::<$native>($bytes) {
            let postcard: Vec<u8> = postcard::to_stdvec(&value).unwrap();
            let read: $native = postcard::from_bytes(postcard.as_slice()).unwrap();
            assert_eq!(read, value, "{name}: postcard");

            let mut cbor: Vec<u8> = Vec::default();
            ciborium::into_writer(&value, &mut cbor).unwrap();
            let read: $native = ciborium::from_reader(cbor.as_slice()).unwrap();
            assert_eq!(read, value, "{name}: cbor");

            if let Ok(encoded) = value.encode_to_vec() {
                let decoded: $native = <$native>::decode_from_slice(&encoded).unwrap();
                assert_eq!(decoded, value, "{name}: binary");
            }
        }
        if let Ok(encoded) = <$ref>::new($bytes) {
            let value: $native = encoded.decode();

            let mut cbor: Vec<u8> = Vec::default();
            ciborium::into_writer(&value, &mut cbor).unwrap();
            let read: $native = ciborium::from_reader(cbor.as_slice()).unwrap();
            assert_eq!(read, value, "{name}: ref cbor");

            let postcard: Vec<u8> = postcard::to_stdvec(&value).unwrap();
            let read: $native = postcard::from_bytes(postcard.as_slice()).unwrap();
            assert_eq!(read, value, "{name}: ref postcard");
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
