#[macro_use]
mod support;

use proto_packet::types::{Date, Duration, Float32, Float64, Microtime, Millitime, Nanotime};
use proto_packet_test::variants::optional_cases::{
    FloatCases, FloatCasesBuf, FloatCasesRef, FloatCasesView, GeneralCases, GeneralCasesBuf,
    GeneralCasesRef, GeneralCasesView, IntegerCases, IntegerCasesBuf, IntegerCasesRef,
    IntegerCasesView, ListCases, ListCasesBuf, ListCasesRef, ListCasesView, NamedCases,
    NamedCasesBuf, NamedCasesRef, NamedCasesView, TimeCases, TimeCasesBuf, TimeCasesRef,
    TimeCasesView,
};
use std::collections::BTreeMap;
use support::uuid;

#[test]
fn general_cases() {
    for value in [
        GeneralCases::One(None),
        GeneralCases::One(Some(false)),
        GeneralCases::Two(None),
        GeneralCases::Two(Some(uuid())),
        GeneralCases::Three(Some('a')),
        GeneralCases::Four(None),
        GeneralCases::Four(Some(String::default())),
    ] {
        check_forms!(
            &value,
            GeneralCases,
            GeneralCasesRef,
            GeneralCasesBuf,
            GeneralCasesView
        );
    }

    // [tag][presence][value], where an absent fixed-size value is zeros and an absent
    // variable-size value is only its presence byte
    assert_eq!(encode!(&GeneralCases::One(None)), [1, 0, 0, 0]);
    assert_eq!(encode!(&GeneralCases::One(Some(true))), [1, 0, 1, 1]);
    assert_eq!(encode!(&GeneralCases::Four(None)), [4, 0, 0]);
    assert_eq!(
        encode!(&GeneralCases::Four(Some("a".to_string()))),
        [4, 0, 1, b'a']
    );
}

#[test]
fn integer_cases() {
    for value in [
        IntegerCases::One(None),
        IntegerCases::One(Some(u8::MAX)),
        IntegerCases::Two(Some(u16::MAX)),
        IntegerCases::Three(Some(u32::MAX)),
        IntegerCases::Four(Some(u64::MAX)),
        IntegerCases::Five(Some(u128::MAX)),
        IntegerCases::Six(Some(i8::MIN)),
        IntegerCases::Seven(None),
        IntegerCases::Seven(Some(i16::MIN)),
        IntegerCases::Eight(Some(i32::MIN)),
        IntegerCases::Nine(Some(i64::MIN)),
        IntegerCases::Ten(Some(i128::MIN)),
    ] {
        check_forms!(
            &value,
            IntegerCases,
            IntegerCasesRef,
            IntegerCasesBuf,
            IntegerCasesView
        );
    }
}

#[test]
fn float_cases() {
    for value in [
        FloatCases::One(None),
        FloatCases::One(Some(Float32::new(1.5))),
        FloatCases::Two(Some(Float64::new(f64::NAN))),
    ] {
        check_forms!(
            &value,
            FloatCases,
            FloatCasesRef,
            FloatCasesBuf,
            FloatCasesView
        );
    }
}

#[test]
fn time_cases() {
    for value in [
        TimeCases::One(Some(Nanotime::new(1))),
        TimeCases::Two(None),
        TimeCases::Two(Some(Microtime::new(-2))),
        TimeCases::Three(Some(Millitime::new(3))),
        TimeCases::Four(Some(Date::new(4))),
        TimeCases::Five(None),
        TimeCases::Five(Some(Duration::new(-5))),
    ] {
        check_forms!(&value, TimeCases, TimeCasesRef, TimeCasesBuf, TimeCasesView);
    }
}

#[test]
fn list_cases() {
    for value in [
        ListCases::One(None),
        ListCases::One(Some([1, 2, 3])),
        ListCases::Two(Some(Vec::default())),
        ListCases::Two(None),
        ListCases::Three(Some(BTreeMap::from([("a".to_string(), 1)]))),
    ] {
        check_forms!(&value, ListCases, ListCasesRef, ListCasesBuf, ListCasesView);
    }
}

#[test]
fn named_cases() {
    for value in [
        NamedCases::One(None),
        NamedCases::One(Some(GeneralCases::One(None))),
        NamedCases::One(Some(GeneralCases::Four(Some("a".to_string())))),
    ] {
        check_forms!(
            &value,
            NamedCases,
            NamedCasesRef,
            NamedCasesBuf,
            NamedCasesView
        );
    }

    // an absent variant has no presence byte, since a variant is never empty
    assert_eq!(encode!(&NamedCases::One(None)), [1, 0]);
}

#[test]
fn buf_setters() {
    // a case of a buf is set to no value and to a value, in the place of any other case
    let mut buf: GeneralCasesBuf = GeneralCasesBuf::try_from(&GeneralCases::One(None)).unwrap();
    buf.set_one(&Some(true)).unwrap();
    assert_eq!(buf.as_bytes(), encode!(&GeneralCases::One(Some(true))));
    buf.set_three(&None).unwrap();
    assert_eq!(buf.as_bytes(), encode!(&GeneralCases::Three(None)));
    buf.set_three(&Some('a')).unwrap();
    assert_eq!(buf.as_bytes(), encode!(&GeneralCases::Three(Some('a'))));
    buf.set_two(&Some(uuid())).unwrap();
    assert_eq!(buf.as_bytes(), encode!(&GeneralCases::Two(Some(uuid()))));
    buf.set_one(&None).unwrap();
    assert_eq!(buf.as_bytes(), encode!(&GeneralCases::One(None)));
}
