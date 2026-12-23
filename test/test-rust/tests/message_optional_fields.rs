#[macro_use]
mod support;

use proto_packet::types::{Date, Duration, Float32, Float64, Microtime, Millitime, Nanotime};
use proto_packet_test::messages::optional_fields::{
    FloatFields, FloatFieldsBuf, FloatFieldsRef, FloatFieldsView, GeneralFields, GeneralFieldsBuf,
    GeneralFieldsRef, GeneralFieldsView, IntegerFields, IntegerFieldsBuf, IntegerFieldsRef,
    IntegerFieldsView, ListFields, ListFieldsBuf, ListFieldsRef, ListFieldsView, NamedFields,
    NamedFieldsBuf, NamedFieldsRef, NamedFieldsView, TimeFields, TimeFieldsBuf, TimeFieldsRef,
    TimeFieldsView,
};
use std::collections::BTreeMap;
use support::{bits, join, le16, uuid};

/// Creates a `GeneralFields` with every field and every value.
fn general() -> GeneralFields {
    GeneralFields::default()
        .with_one(Some(Some(true)))
        .with_two(Some(Some(uuid())))
        .with_three(Some(Some('a')))
        .with_four(Some(Some("text".to_string())))
}

/// Creates a `GeneralFields` with every field, but no values.
fn general_absent() -> GeneralFields {
    GeneralFields::default()
        .with_one(Some(None))
        .with_two(Some(None))
        .with_three(Some(None))
        .with_four(Some(None))
}

#[test]
fn general_fields() {
    for value in [
        GeneralFields::default(),
        general(),
        general_absent(),
        GeneralFields::default().with_four(Some(Some(String::default()))),
    ] {
        check_forms!(
            &value,
            GeneralFields,
            GeneralFieldsRef,
            GeneralFieldsBuf,
            GeneralFieldsView
        );
    }

    // a field is absent, present without a value, or present with a value, where the value is
    // a presence byte and then the `bool`, which is zero when it is absent
    assert!(encode!(&GeneralFields::default()).is_empty());
    assert_eq!(
        encode!(&GeneralFields::default().with_one(Some(None))),
        join(&[&le16(0), &bits(&[1]), &[0, 0]])
    );
    assert_eq!(
        encode!(&GeneralFields::default().with_one(Some(Some(true)))),
        join(&[&le16(0), &bits(&[1]), &[1, 1]])
    );

    // an absent `string` is only its presence byte
    assert_eq!(
        encode!(&GeneralFields::default().with_four(Some(None))),
        join(&[&le16(0), &bits(&[4]), &[0]])
    );
}

#[test]
fn integer_fields() {
    for value in [
        IntegerFields::default(),
        IntegerFields::default()
            .with_one(Some(None))
            .with_five(Some(Some(u128::MAX)))
            .with_ten(Some(Some(i128::MIN))),
        IntegerFields::default()
            .with_two(Some(Some(0)))
            .with_seven(Some(None)),
        IntegerFields::default()
            .with_three(Some(Some(u32::MAX)))
            .with_four(Some(Some(u64::MAX)))
            .with_six(Some(Some(i8::MIN)))
            .with_eight(Some(Some(i32::MIN)))
            .with_nine(Some(Some(i64::MIN))),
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
            .with_one(Some(None))
            .with_two(Some(Some(Float64::new(f64::NAN)))),
        FloatFields::default().with_one(Some(Some(Float32::new(-1.5)))),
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
            .with_one(Some(Some(Nanotime::new(1))))
            .with_two(Some(None))
            .with_three(Some(Some(Millitime::new(3))))
            .with_four(Some(None))
            .with_five(Some(Some(Duration::new(-5)))),
        TimeFields::default()
            .with_two(Some(Some(Microtime::new(2))))
            .with_four(Some(Some(Date::new(4)))),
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
            .with_one(Some(Some([1, 2, 3])))
            .with_two(Some(Some(vec![4, 5])))
            .with_three(Some(Some(BTreeMap::from([("a".to_string(), 1)])))),
        ListFields::default()
            .with_one(Some(None))
            .with_two(Some(Some(Vec::default())))
            .with_three(Some(None)),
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
        NamedFields::default().with_one(Some(None)),
        NamedFields::default().with_one(Some(Some(general()))),
        NamedFields::default().with_one(Some(Some(GeneralFields::default()))),
    ] {
        check_forms!(
            &value,
            NamedFields,
            NamedFieldsRef,
            NamedFieldsBuf,
            NamedFieldsView
        );
    }

    // a present message without fields is a presence byte of 1 and then no bytes
    assert_eq!(
        encode!(&NamedFields::default().with_one(Some(Some(GeneralFields::default())))),
        join(&[&le16(0), &bits(&[1]), &[1]])
    );
}

#[test]
fn buf_setters() {
    // a field of a buf is set to no value, to a value, to a value of another length, and removed
    let empty: GeneralFields = GeneralFields::default();
    let mut buf: GeneralFieldsBuf = GeneralFieldsBuf::try_from(&empty).unwrap();
    let test_cases: [Option<Option<String>>; 5] = [
        Some(None),
        Some(Some("a".to_string())),
        Some(Some("a longer text".to_string())),
        Some(Some(String::default())),
        None,
    ];
    for four in test_cases {
        buf.set_four(four.as_ref()).unwrap();
        buf.set_one(Some(&four.as_ref().map(Option::is_some)))
            .unwrap();
        let expected: GeneralFields = empty
            .clone()
            .with_one(Some(four.as_ref().map(Option::is_some)))
            .with_four(four.clone());
        assert_eq!(buf.as_bytes(), encode!(&expected), "{four:?}");
        buf.set_one(None).unwrap();
        assert_eq!(
            buf.as_bytes(),
            encode!(&expected.with_one(None)),
            "{four:?}"
        );
    }
    assert!(buf.as_bytes().is_empty());
}
