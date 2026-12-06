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
use support::uuid;

/// Creates a `GeneralFields` with every field.
fn general() -> GeneralFields {
    GeneralFields::default()
        .with_one(Some(true))
        .with_two(Some(uuid()))
        .with_three(Some('a'))
        .with_four(Some("text".to_string()))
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

    // a message without fields is no bytes, & one with a field is [count][tag][value]
    assert!(encode!(&GeneralFields::default()).is_empty());
    assert_eq!(
        encode!(&GeneralFields::default().with_one(Some(true))),
        [1, 0, 1, 0, 1]
    );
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
