//! Checks numeric and time text parsers and binary decoders on arbitrary bytes.

#![no_main]

use libfuzzer_sys::fuzz_target;
use proto_packet::io::{BigIntRef, decode, encode_to_vec};
use proto_packet::types::{
    BigInt, Date, Fixed64, Fixed128, Float16, Float32, Float64, Float128, Probability8,
    Probability16, Probability32, TimeOfDay,
};

/// Checks a parsed `Fixed64` value for text and binary round-trips.
fn check_fixed64<const P: u32, const S: u32>(text: &str) {
    if let Some(value) = Fixed64::<P, S>::from_text(text) {
        let formatted: String = value.to_string();
        assert_eq!(Fixed64::<P, S>::from_text(&formatted), Some(value));
        let encoded: Vec<u8> = encode_to_vec(&value).unwrap();
        let decoded: Fixed64<P, S> = decode(&encoded).unwrap();
        assert_eq!(decoded, value);
    }
}

/// Checks a parsed `Fixed128` value for text and binary round-trips.
fn check_fixed128<const P: u32, const S: u32>(text: &str) {
    if let Some(value) = Fixed128::<P, S>::from_text(text) {
        let formatted: String = value.to_string();
        assert_eq!(Fixed128::<P, S>::from_text(&formatted), Some(value));
        let encoded: Vec<u8> = encode_to_vec(&value).unwrap();
        let decoded: Fixed128<P, S> = decode(&encoded).unwrap();
        assert_eq!(decoded, value);
    }
}

fuzz_target!(|bytes: &[u8]| {
    if let Ok(text) = std::str::from_utf8(bytes) {
        if let Some(value) = Float128::from_text(text) {
            let formatted: String = value.to_text();
            assert_eq!(Float128::from_text(&formatted), Some(value));
            let encoded: Vec<u8> = encode_to_vec(&value).unwrap();
            let decoded: Float128 = decode(&encoded).unwrap();
            assert_eq!(decoded, value);
        }
        check_fixed64::<18, 2>(text);
        check_fixed64::<5, 0>(text);
        check_fixed64::<9, 9>(text);
        check_fixed128::<38, 10>(text);
        check_fixed128::<19, 0>(text);
        check_fixed128::<38, 38>(text);
        if let Some(value) = BigInt::from_text(text) {
            let formatted: String = value.to_string();
            assert_eq!(BigInt::from_text(&formatted), Some(value.clone()));
            let encoded: Vec<u8> = encode_to_vec(&value).unwrap();
            let decoded: BigInt = decode(&encoded).unwrap();
            assert_eq!(decoded, value);
        }
    }

    if let Ok(big) = BigIntRef::new(bytes) {
        let decoded: BigInt = big.decode();
        assert_eq!(encode_to_vec(&decoded).unwrap(), bytes);
        assert_eq!(encode_to_vec(&big).unwrap(), bytes);
        assert_eq!(BigInt::from_text(&decoded.to_string()), Some(decoded));
    }
    if let Ok(value) = decode::<Float16>(bytes) {
        assert_eq!(encode_to_vec(&value).unwrap(), bytes);
    }
    if let Ok(value) = decode::<Float32>(bytes) {
        assert_eq!(encode_to_vec(&value).unwrap(), bytes);
    }
    if let Ok(value) = decode::<Float64>(bytes) {
        assert_eq!(encode_to_vec(&value).unwrap(), bytes);
    }
    if let Ok(value) = decode::<Float128>(bytes) {
        assert_eq!(encode_to_vec(&value).unwrap(), bytes);
        assert_eq!(Float128::from_text(&value.to_text()), Some(value));
    }
    if let Ok(value) = decode::<Fixed64<18, 2>>(bytes) {
        assert_eq!(encode_to_vec(&value).unwrap(), bytes);
    }
    if let Ok(value) = decode::<Fixed128<38, 10>>(bytes) {
        assert_eq!(encode_to_vec(&value).unwrap(), bytes);
    }
    if let Ok(value) = decode::<Probability8>(bytes) {
        assert_eq!(encode_to_vec(&value).unwrap(), bytes);
    }
    if let Ok(value) = decode::<Probability16>(bytes) {
        assert_eq!(encode_to_vec(&value).unwrap(), bytes);
    }
    if let Ok(value) = decode::<Probability32>(bytes) {
        assert_eq!(encode_to_vec(&value).unwrap(), bytes);
    }
    if let Ok(value) = decode::<Date>(bytes) {
        assert_eq!(encode_to_vec(&value).unwrap(), bytes);
    }
    if let Ok(value) = decode::<TimeOfDay>(bytes) {
        assert_eq!(encode_to_vec(&value).unwrap(), bytes);
        assert_eq!(
            TimeOfDay::from_parts(
                value.hour(),
                value.minute(),
                value.second(),
                value.nanosecond(),
            ),
            Some(value)
        );
    }
    if bytes.len() >= 7 {
        let nano: u32 = u32::from_le_bytes([bytes[3], bytes[4], bytes[5], bytes[6]]);
        if let Some(tod) = TimeOfDay::from_parts(bytes[0], bytes[1], bytes[2], nano) {
            assert_eq!(tod.hour(), bytes[0]);
            assert_eq!(tod.minute(), bytes[1]);
            assert_eq!(tod.second(), bytes[2]);
            assert_eq!(tod.nanosecond(), nano);
        }
    }
});
