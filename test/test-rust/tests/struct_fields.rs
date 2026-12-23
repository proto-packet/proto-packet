#[macro_use]
mod support;

use proto_packet::types::{Date, Duration, Float32, Float64, Microtime, Millitime, Nanotime, Uuid};
use proto_packet_test::structs::fields::{
    FloatFields, FloatFieldsBuf, FloatFieldsRef, FloatFieldsView, GeneralFields, GeneralFieldsBuf,
    GeneralFieldsRef, GeneralFieldsView, IntegerFields, IntegerFieldsBuf, IntegerFieldsRef,
    IntegerFieldsView, ListFields, ListFieldsBuf, ListFieldsRef, ListFieldsView, NamedFields,
    NamedFieldsBuf, NamedFieldsRef, NamedFieldsView, TimeFields, TimeFieldsBuf, TimeFieldsRef,
    TimeFieldsView,
};
use std::collections::BTreeMap;
use support::uuid;

/// Creates a `GeneralFields` with the `one` and the `four` fields.
fn general(one: bool, four: &str) -> GeneralFields {
    GeneralFields::new(one, uuid(), 'a', four.to_string())
}

#[test]
fn general_fields() {
    for value in [
        general(false, ""),
        general(true, "text"),
        GeneralFields::new(true, Uuid::nil(), char::MAX, "é".to_string()),
    ] {
        check_forms!(
            &value,
            GeneralFields,
            GeneralFieldsRef,
            GeneralFieldsBuf,
            GeneralFieldsView
        );
    }

    // [two: uuid][three: char][bits: one][four], where `four` is the one entry of the tail
    let bytes: Vec<u8> = encode!(&general(true, "hi"));
    assert_eq!(&bytes[..16], uuid().as_bytes());
    assert_eq!(&bytes[16..], [b'a', 0, 0, 0, 1, b'h', b'i']);
}

#[test]
fn integer_fields() {
    for value in [
        IntegerFields::new(0, 0, 0, 0, 0, 0, 0, 0, 0, 0),
        IntegerFields::new(1, 2, 3, 4, 5, -6, -7, -8, -9, -10),
        IntegerFields::new(
            u8::MAX,
            u16::MAX,
            u32::MAX,
            u64::MAX,
            u128::MAX,
            i8::MIN,
            i16::MIN,
            i32::MIN,
            i64::MIN,
            i128::MIN,
        ),
    ] {
        check_forms!(
            &value,
            IntegerFields,
            IntegerFieldsRef,
            IntegerFieldsBuf,
            IntegerFieldsView
        );
    }
}

#[test]
fn float_fields() {
    for value in [
        FloatFields::new(Float32::new(0.0), Float64::new(0.0)),
        FloatFields::new(Float32::new(-1.5), Float64::new(f64::MAX)),
        FloatFields::new(Float32::new(f32::NAN), Float64::new(f64::INFINITY)),
        // each float is halfway between the two shortest texts that read back as it
        // - The first is `230181.625`, whose texts are `230181.62` and `230181.63`.
        FloatFields::new(
            Float32::new(f32::from_bits(0x4860_C968)),
            Float64::new(f64::from_bits(0x431C_028A_F07E_7029)),
        ),
        FloatFields::new(
            Float32::new(f32::from_bits(0x4A71_DFC9)),
            Float64::new(f64::from_bits(0x431B_16FC_0115_D545)),
        ),
    ] {
        check_forms!(
            &value,
            FloatFields,
            FloatFieldsRef,
            FloatFieldsBuf,
            FloatFieldsView
        );
    }
}

#[test]
fn time_fields() {
    for value in [
        TimeFields::new(
            Nanotime::new(0),
            Microtime::new(0),
            Millitime::new(0),
            Date::new(0),
            Duration::new(0),
        ),
        TimeFields::new(
            Nanotime::new(i64::MIN),
            Microtime::new(-1),
            Millitime::new(1_700_000_000_000),
            Date::new(i32::MAX),
            Duration::new(-5),
        ),
    ] {
        check_forms!(
            &value,
            TimeFields,
            TimeFieldsRef,
            TimeFieldsBuf,
            TimeFieldsView
        );
    }
}

#[test]
fn list_fields() {
    for value in [
        ListFields::new([0; 3], Vec::default(), BTreeMap::default()),
        ListFields::new(
            [1, 2, 3],
            vec![4, 5],
            BTreeMap::from([("a".to_string(), 1), ("bc".to_string(), 2)]),
        ),
    ] {
        check_forms!(
            &value,
            ListFields,
            ListFieldsRef,
            ListFieldsBuf,
            ListFieldsView
        );
    }
}

#[test]
fn named_fields() {
    for value in [
        NamedFields::new(general(false, "")),
        NamedFields::new(general(true, "text")),
    ] {
        check_forms!(
            &value,
            NamedFields,
            NamedFieldsRef,
            NamedFieldsBuf,
            NamedFieldsView
        );
    }
}

#[test]
fn encoded_len() {
    // a fixed-size struct has its encoded length as a constant
    let integers: IntegerFields = IntegerFields::new(1, 2, 3, 4, 5, 6, 7, 8, 9, 10);
    let floats: FloatFields = FloatFields::new(Float32::new(1.0), Float64::new(2.0));
    let test_cases: &[(usize, usize)] = &[
        (IntegerFields::ENCODED_LEN, integers.encoded_len().unwrap()),
        (FloatFields::ENCODED_LEN, floats.encoded_len().unwrap()),
    ];
    for (constant, len) in test_cases {
        assert_eq!(constant, len);
    }
    assert_eq!(IntegerFields::ENCODED_LEN, 62);

    // it sizes a buffer on the stack
    let mut bytes: [u8; FloatFields::ENCODED_LEN] = [0; FloatFields::ENCODED_LEN];
    assert_eq!(floats.encode_to_slice(&mut bytes).unwrap(), 12);
    assert_eq!(FloatFields::decode_from_slice(&bytes).unwrap(), floats);
}
