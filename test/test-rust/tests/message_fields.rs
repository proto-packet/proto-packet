#[macro_use]
mod support;

use proto_packet::types::{Date, Duration, Float32, Float64, Microtime, Millitime, Nanotime};
use proto_packet_test::messages::fields::{
    FloatFields, FloatFieldsBuf, FloatFieldsRef, FloatFieldsView, GeneralFields, GeneralFieldsBuf,
    GeneralFieldsRef, GeneralFieldsView, IntegerFields, IntegerFieldsBuf, IntegerFieldsRef,
    IntegerFieldsView, ListFields, ListFieldsBuf, ListFieldsRef, ListFieldsView, NamedFields,
    NamedFieldsBuf, NamedFieldsRef, NamedFieldsView, TimeFields, TimeFieldsBuf, TimeFieldsRef,
    TimeFieldsView,
};
use std::collections::BTreeMap;
use support::{bits, join, le16, uuid};

/// Creates a `GeneralFields` with every field.
fn general() -> GeneralFields {
    GeneralFields::default()
        .with_one(Some(true))
        .with_two(Some(uuid()))
        .with_three(Some('a'))
        .with_four(Some("text".to_string()))
}

/// The number of fields of an `IntegerFields`.
const INTEGER_FIELDS: usize = 10;

/// Creates the `IntegerFields` with the fields of the `mask`.
///
/// The bit `n` of the `mask` is the field with the tag number `n + 1`, whose value is its tag.
fn integers(mask: u32) -> IntegerFields {
    let has = |bit: u32| -> bool { mask & (1 << bit) != 0 };
    IntegerFields::default()
        .with_one(has(0).then_some(1))
        .with_two(has(1).then_some(2))
        .with_three(has(2).then_some(3))
        .with_four(has(3).then_some(4))
        .with_five(has(4).then_some(5))
        .with_six(has(5).then_some(6))
        .with_seven(has(6).then_some(7))
        .with_eight(has(7).then_some(8))
        .with_nine(has(8).then_some(9))
        .with_ten(has(9).then_some(10))
}

/// Reads each field of the `integers` with its getter.
fn integer_getters(integers: IntegerFieldsRef<'_>) -> [Option<i128>; INTEGER_FIELDS] {
    [
        integers.one().map(i128::from),
        integers.two().map(i128::from),
        integers.three().map(i128::from),
        integers.four().map(i128::from),
        integers.five().map(|five: u128| five as i128),
        integers.six().map(i128::from),
        integers.seven().map(i128::from),
        integers.eight().map(i128::from),
        integers.nine().map(i128::from),
        integers.ten(),
    ]
}

#[test]
fn general_fields() {
    for value in [
        GeneralFields::default(),
        general(),
        GeneralFields::default().with_four(Some(String::default())),
    ] {
        check_forms!(
            &value,
            GeneralFields,
            GeneralFieldsRef,
            GeneralFieldsBuf,
            GeneralFieldsView
        );
    }

    // a message without fields is no bytes, and one with a field is [high count][bits][value]
    assert!(encode!(&GeneralFields::default()).is_empty());
    assert_eq!(
        encode!(&GeneralFields::default().with_one(Some(true))),
        join(&[&le16(0), &bits(&[1]), &[1]])
    );
}

#[test]
fn strings_of_every_length() {
    // a string is checked and copied a few bytes at a time, in ways picked by its length
    let text: String = ('a'..='z').cycle().take(80).collect();

    // characters of each size, and sequences that are too long, surrogates, too large or cut off
    let sequences: [(&[u8], bool); 10] = [
        ("é".as_bytes(), true),
        ("中".as_bytes(), true),
        ("😀".as_bytes(), true),
        ("\u{10FFFF}".as_bytes(), true),
        (&[0xC0, 0x80], false),
        (&[0xE0, 0x80, 0x80], false),
        (&[0xED, 0xA0, 0x80], false),
        (&[0xF4, 0x90, 0x80, 0x80], false),
        (&[0xE2, 0x82], false),
        (&[0xF0, 0x9F, 0x98], false),
    ];
    for len in 0..=text.len() {
        let value: GeneralFields =
            GeneralFields::default().with_four(Some(text[..len].to_string()));
        let bytes: Vec<u8> = encode!(&value);
        check_every_byte_written!(&value, &bytes);
        assert_eq!(
            GeneralFields::decode_from_slice(&bytes).unwrap(),
            value,
            "len: {len}"
        );

        // a byte that isn't ASCII is found wherever it is, and the string is still checked as UTF-8
        let start: usize = bytes.len() - len;
        for at in start..bytes.len() {
            for byte in [0x80, 0xC3, 0xFF] {
                let mut bytes: Vec<u8> = bytes.clone();
                bytes[at] = byte;
                assert!(
                    GeneralFieldsRef::new(&bytes).is_err(),
                    "len: {len}, at: {at}"
                );
            }
            for (sequence, is_valid) in sequences {
                if at + sequence.len() <= bytes.len() {
                    let mut bytes: Vec<u8> = bytes.clone();
                    bytes[at..at + sequence.len()].copy_from_slice(sequence);
                    assert_eq!(
                        GeneralFieldsRef::new(&bytes).is_ok(),
                        is_valid,
                        "len: {len}, at: {at}, sequence: {sequence:x?}"
                    );
                }
            }
        }
    }
}

#[test]
fn integer_fields() {
    for value in [
        IntegerFields::default(),
        IntegerFields::default()
            .with_one(Some(u8::MAX))
            .with_five(Some(u128::MAX))
            .with_ten(Some(i128::MIN)),
        IntegerFields::default()
            .with_two(Some(u16::MAX))
            .with_three(Some(u32::MAX))
            .with_four(Some(u64::MAX))
            .with_six(Some(i8::MIN))
            .with_seven(Some(i16::MIN))
            .with_eight(Some(i32::MIN))
            .with_nine(Some(i64::MIN)),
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
        FloatFields::default(),
        FloatFields::default()
            .with_one(Some(Float32::new(1.5)))
            .with_two(Some(Float64::new(f64::NAN))),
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
        TimeFields::default(),
        TimeFields::default()
            .with_one(Some(Nanotime::new(1)))
            .with_two(Some(Microtime::new(2)))
            .with_three(Some(Millitime::new(3)))
            .with_four(Some(Date::new(4)))
            .with_five(Some(Duration::new(5))),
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
        ListFields::default(),
        ListFields::default()
            .with_one(Some([1, 2, 3]))
            .with_two(Some(vec![4, 5]))
            .with_three(Some(BTreeMap::from([("a".to_string(), 1)]))),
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
        NamedFields::default(),
        NamedFields::default().with_one(Some(general())),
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
fn every_set_of_integer_fields() {
    // a getter finds its field wherever it is among the fields that are present, and a decode
    // reads the same fields, in one pass or by their tags
    for mask in 0..1u32 << INTEGER_FIELDS {
        let native: IntegerFields = integers(mask);
        let bytes: Vec<u8> = native.encode_to_vec().unwrap();
        let encoded: IntegerFieldsRef<'_> = IntegerFieldsRef::new(bytes.as_slice()).unwrap();
        let expected: [Option<i128>; INTEGER_FIELDS] = std::array::from_fn(|bit: usize| {
            let is_present: bool = mask & (1 << bit) != 0;
            is_present.then_some(bit as i128 + 1)
        });
        assert_eq!(integer_getters(encoded), expected, "mask={mask:#b}");
        assert_eq!(encoded.decode(), native, "mask={mask:#b}");
    }
}
