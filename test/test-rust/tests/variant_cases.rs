#[macro_use]
mod support;

use proto_packet::types::{Date, Duration, Float32, Float64, Microtime, Millitime, Nanotime};
use proto_packet_test::variants::cases::{
    FloatCases, FloatCasesBuf, FloatCasesRef, FloatCasesView, GeneralCases, GeneralCasesBuf,
    GeneralCasesRef, GeneralCasesView, IntegerCases, IntegerCasesBuf, IntegerCasesRef,
    IntegerCasesView, ListCases, ListCasesBuf, ListCasesRef, ListCasesView, NamedCases,
    NamedCasesBuf, NamedCasesRef, NamedCasesView, TimeCases, TimeCasesBuf, TimeCasesRef,
    TimeCasesView,
};
use std::collections::{BTreeMap, BTreeSet};
use support::uuid;

#[test]
fn general_cases() {
    for value in [
        GeneralCases::One(true),
        GeneralCases::Two(uuid()),
        GeneralCases::Three('a'),
        GeneralCases::Four("text".to_string()),
    ] {
        check_forms!(
            &value,
            GeneralCases,
            GeneralCasesRef,
            GeneralCasesBuf,
            GeneralCasesView
        );
    }

    // [tag][value]
    assert_eq!(encode!(&GeneralCases::One(true)), [1, 0, 1]);
}

#[test]
fn integer_cases() {
    for value in [
        IntegerCases::One(u8::MAX),
        IntegerCases::Two(u16::MAX),
        IntegerCases::Three(u32::MAX),
        IntegerCases::Four(u64::MAX),
        IntegerCases::Five(u128::MAX),
        IntegerCases::Six(i8::MIN),
        IntegerCases::Seven(i16::MIN),
        IntegerCases::Eight(i32::MIN),
        IntegerCases::Nine(i64::MIN),
        IntegerCases::Ten(i128::MIN),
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
        FloatCases::One(Float32::new(1.5)),
        FloatCases::One(Float32::new(f32::from_bits(1))),
        FloatCases::One(Float32::new(f32::from_bits(3))),
        FloatCases::One(Float32::new(f32::from_bits(7))),
        FloatCases::One(Float32::new(f32::MIN_POSITIVE)),
        FloatCases::Two(Float64::new(f64::NAN)),
        FloatCases::Two(Float64::new(f64::from_bits(1))),
        FloatCases::Two(Float64::new(f64::from_bits(10))),
        FloatCases::Two(Float64::new(-f64::from_bits(20))),
        FloatCases::Two(Float64::new(f64::MIN_POSITIVE)),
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
        TimeCases::One(Nanotime::new(1)),
        TimeCases::Two(Microtime::new(2)),
        TimeCases::Three(Millitime::new(3)),
        TimeCases::Four(Date::new(4)),
        TimeCases::Five(Duration::new(5)),
    ] {
        check_forms!(&value, TimeCases, TimeCasesRef, TimeCasesBuf, TimeCasesView);
    }
}

#[test]
fn list_cases() {
    for value in [
        ListCases::One([1, 2, 3]),
        ListCases::Two(vec![4, 5]),
        ListCases::Three(BTreeMap::from([("a".to_string(), 1)])),
        ListCases::Four(BTreeSet::from(["b".to_string(), "a".to_string()])),
        ListCases::Four(BTreeSet::default()),
    ] {
        check_forms!(&value, ListCases, ListCasesRef, ListCasesBuf, ListCasesView);
    }
}

#[test]
fn named_cases() {
    for value in [
        NamedCases::One(GeneralCases::One(false)),
        NamedCases::One(GeneralCases::Four(String::default())),
    ] {
        check_forms!(
            &value,
            NamedCases,
            NamedCasesRef,
            NamedCasesBuf,
            NamedCasesView
        );
    }
}
