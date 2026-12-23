#[macro_use]
mod support;

use proto_packet::types::{Date, Duration, Float32, Float64, Microtime, Millitime, Nanotime};
use proto_packet_test::structs::optional_fields::{
    FloatFields, FloatFieldsBuf, FloatFieldsRef, FloatFieldsView, GeneralFields, GeneralFieldsBuf,
    GeneralFieldsMut, GeneralFieldsRef, GeneralFieldsView, IntegerFields, IntegerFieldsBuf,
    IntegerFieldsRef, IntegerFieldsView, ListFields, ListFieldsBuf, ListFieldsRef, ListFieldsView,
    NamedFields, NamedFieldsBuf, NamedFieldsRef, NamedFieldsView, TimeFields, TimeFieldsBuf,
    TimeFieldsRef, TimeFieldsView,
};
use std::collections::BTreeMap;
use support::uuid;

/// Creates a `GeneralFields` with every field.
fn general() -> GeneralFields {
    GeneralFields::new(Some(true), Some(uuid()), Some('a'), Some("hi".to_string()))
}

/// Creates a `GeneralFields` without fields.
fn general_absent() -> GeneralFields {
    GeneralFields::new(None, None, None, None)
}

#[test]
fn general_fields() {
    for value in [
        general_absent(),
        general(),
        GeneralFields::new(Some(false), None, Some('\0'), Some(String::default())),
    ] {
        check_forms!(
            &value,
            GeneralFields,
            GeneralFieldsRef,
            GeneralFieldsBuf,
            GeneralFieldsView
        );
    }

    // [two: uuid][three: char][bits][four], where the bits are in the declared order: one
    // present, one, two present, three present, four present
    assert_eq!(encode!(&general_absent()), vec![0; 21]);
    let bytes: Vec<u8> = encode!(&general());
    assert_eq!(&bytes[..16], uuid().as_bytes());
    assert_eq!(&bytes[16..], [b'a', 0, 0, 0, 0b1_1111, b'h', b'i']);

    // a present `false` and a present empty string keep their presence bits
    let value: GeneralFields = general_absent()
        .with_one(Some(false))
        .with_four(Some(String::default()));
    assert_eq!(encode!(&value)[20], 0b1_0001);

    // an absent field must be zeros
    let mut bytes: Vec<u8> = encode!(&general_absent());
    bytes[16] = b'a';
    assert!(GeneralFieldsRef::new(&bytes).is_err());
}

#[test]
fn general_fields_setters() {
    let mut bytes: Vec<u8> = encode!(&general());
    let mut value: GeneralFieldsMut<'_> = GeneralFieldsMut::new(&mut bytes).unwrap();
    value.set_one(Some(false));
    value.set_two(None);
    value.set_three(None);
    let expected: GeneralFields = general()
        .with_one(Some(false))
        .with_two(None)
        .with_three(None);
    assert_eq!(bytes, encode!(&expected));

    let mut buf: GeneralFieldsBuf = GeneralFieldsBuf::try_from(&general()).unwrap();
    buf.set_four(None).unwrap();
    assert_eq!(buf.decode(), general().with_four(None));
    buf.set_four(Some("")).unwrap();
    assert_eq!(buf.decode(), general().with_four(Some(String::default())));
}

#[test]
fn integer_fields() {
    for value in [
        IntegerFields::new(None, None, None, None, None, None, None, None, None, None),
        IntegerFields::new(
            Some(0),
            Some(0),
            Some(0),
            Some(0),
            Some(0),
            Some(0),
            Some(0),
            Some(0),
            Some(0),
            Some(0),
        ),
        IntegerFields::new(
            Some(u8::MAX),
            None,
            Some(u32::MAX),
            None,
            Some(u128::MAX),
            Some(i8::MIN),
            None,
            Some(i32::MIN),
            None,
            Some(i128::MIN),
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

    // the 10 presence bits are 2 bytes after the 62 bytes of the values
    let value: IntegerFields = IntegerFields::new(
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        Some(1),
    );
    let bytes: Vec<u8> = encode!(&value);
    assert_eq!(bytes.len(), 64);
    assert_eq!(&bytes[62..], [0, 0b10]);
}

#[test]
fn float_fields() {
    for value in [
        FloatFields::new(None, None),
        FloatFields::new(Some(Float32::new(0.0)), Some(Float64::new(f64::NAN))),
        FloatFields::new(None, Some(Float64::new(-1.5))),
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
        TimeFields::new(None, None, None, None, None),
        TimeFields::new(
            Some(Nanotime::new(1)),
            Some(Microtime::new(-2)),
            Some(Millitime::new(3)),
            Some(Date::new(4)),
            Some(Duration::new(5)),
        ),
        TimeFields::new(Some(Nanotime::new(0)), None, None, Some(Date::new(0)), None),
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
        ListFields::new(None, None, None),
        ListFields::new(
            Some([1, 2, 3]),
            Some(vec![4, 5]),
            Some(BTreeMap::from([("a".to_string(), 1)])),
        ),
        ListFields::new(
            Some([0; 3]),
            Some(Vec::default()),
            Some(BTreeMap::default()),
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

    // [one: [3]u8][bits][1 end], then 2 empty entries when they are absent
    assert_eq!(
        encode!(&ListFields::new(None, None, None)),
        [0, 0, 0, 0, 4, 0, 0, 0]
    );
    let bytes: Vec<u8> = encode!(&ListFields::new(None, Some(Vec::default()), None));
    assert_eq!(bytes, [0, 0, 0, 0b10, 4, 0, 0, 0]);

    let mut buf: ListFieldsBuf =
        ListFieldsBuf::try_from(&ListFields::new(None, None, None)).unwrap();
    buf.set_one(Some(&[7, 8, 9]));
    buf.set_two(&[1u8][..]).unwrap();
    assert_eq!(
        buf.decode(),
        ListFields::new(Some([7, 8, 9]), Some(vec![1]), None)
    );
}

#[test]
fn named_fields() {
    for value in [
        NamedFields::new(None),
        NamedFields::new(Some(general_absent())),
        NamedFields::new(Some(general())),
    ] {
        check_forms!(
            &value,
            NamedFields,
            NamedFieldsRef,
            NamedFieldsBuf,
            NamedFieldsView
        );
    }

    // [bits][one], where an absent struct is an empty entry
    assert_eq!(encode!(&NamedFields::new(None)), [0]);
}
