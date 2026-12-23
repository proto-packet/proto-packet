#[macro_use]
mod support;

use proto_packet::types::{Date, Duration, Float32, Float64, Microtime, Millitime, Nanotime, Uuid};
use proto_packet_test::boxing::{BoxedFields, Color as BoxColor, Fork, Node, Point as BoxPoint};
use proto_packet_test::structs::empty::Empty;
use proto_packet_test::structs::fields::{
    FloatFields, GeneralFields, IntegerFields, ListFields, NamedFields, TimeFields,
};
use proto_packet_test::structs::maps::MapFields;
use proto_packet_test::structs::nested::{Point, StructFields};
use proto_packet_test::structs::optional_fields::IntegerFields as OptionalIntegerFields;
use proto_packet_test::structs::optional_values::{Color, OptionalValues, Shape};
use proto_packet_test::structs::sets::SetFields;
use proto_packet_test::structs::types::SpecialTypes;
use std::collections::{BTreeMap, BTreeSet};
use support::{check_serde, from_json, uuid, yaml};

#[test]
fn point() {
    let value: Point = Point::new(1, 2);
    assert_eq!(check_serde(&value), r#"{"x":1,"y":2}"#);
    assert_eq!(yaml(&value), "x: 1\ny: 2\n");

    // the fields are by name, in any order, and a name the struct doesn't have is skipped
    let test_cases: &[(&str, Option<Point>)] = &[
        (r#"{"y":2,"x":1}"#, Some(value)),
        (r#"{"x":1,"z":3,"y":2}"#, Some(value)),
        (r#"{"x":1}"#, None),
        (r#"{"x":1,"y":2,"x":1}"#, None),
        (r#"{"x":1,"y":null}"#, None),
    ];
    for (json, expected) in test_cases {
        assert_eq!(from_json::<Point>(json).ok(), *expected, "json: {json}");
    }
}

#[test]
fn integers() {
    // an integer of more than 32 bits is text, so no reader loses its precision
    let value: IntegerFields = IntegerFields::new(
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
    );
    assert_eq!(
        check_serde(&value),
        concat!(
            r#"{"one":255,"two":65535,"three":4294967295,"four":"18446744073709551615","#,
            r#""five":"340282366920938463463374607431768211455","six":-128,"seven":-32768,"#,
            r#""eight":-2147483648,"nine":"-9223372036854775808","#,
            r#""ten":"-170141183460469231731687303715884105728"}"#
        )
    );

    // a reader takes the text or the number
    let json: &str = r#"{"one":1,"two":2,"three":3,"four":4,"five":"5","six":6,"seven":7,"eight":8,"nine":-9,"ten":10}"#;
    assert_eq!(
        from_json::<IntegerFields>(json).unwrap(),
        IntegerFields::new(1, 2, 3, 4, 5, 6, 7, 8, -9, 10)
    );
    let json: &str = r#"{"one":1,"two":2,"three":3,"four":"-4","five":"5","six":6,"seven":7,"eight":8,"nine":9,"ten":10}"#;
    assert!(from_json::<IntegerFields>(json).is_err());
}

#[test]
fn floats() {
    let test_cases: &[(f32, f64, &str)] = &[
        (1.5, -0.25, r#"{"one":1.5,"two":-0.25}"#),
        (f32::NAN, f64::INFINITY, r#"{"one":"NaN","two":"Infinity"}"#),
        (0.1, f64::NEG_INFINITY, r#"{"one":0.1,"two":"-Infinity"}"#),
    ];
    for (one, two, json) in test_cases {
        let value: FloatFields = FloatFields::new(Float32::new(*one), Float64::new(*two));
        assert_eq!(check_serde(&value), *json, "{value:?}");
    }

    // a reader takes an integer as a float
    assert_eq!(
        from_json::<FloatFields>(r#"{"one":1,"two":-2}"#).unwrap(),
        FloatFields::new(Float32::new(1.0), Float64::new(-2.0))
    );

    // a finite number too large for an `f32` isn't read as infinity
    assert!(from_json::<FloatFields>(r#"{"one":1e40,"two":0}"#).is_err());
    assert!(from_json::<FloatFields>(r#"{"one":0,"two":1e300}"#).is_ok());
}

#[test]
fn times() {
    // a date is its calendar date, and the other times are the text of their integer
    let value: TimeFields = TimeFields::new(
        Nanotime::new(i64::MAX),
        Microtime::new(-2),
        Millitime::new(1_700_000_000_000),
        Date::new(20_779),
        Duration::new(5),
    );
    assert_eq!(
        check_serde(&value),
        concat!(
            r#"{"one":"9223372036854775807","two":"-2","three":"1700000000000","#,
            r#""four":"2026-11-22","five":"5"}"#
        )
    );

    let test_cases: &[(i32, &str)] = &[
        (0, "1970-01-01"),
        (-1, "1969-12-31"),
        (-719_162, "0001-01-01"),
        (-719_528, "0000-01-01"),
        (-719_529, "-0001-12-31"),
        (2_932_896, "9999-12-31"),
        (2_932_897, "+10000-01-01"),
        (i32::MIN, "-5877641-06-23"),
        (i32::MAX, "+5881580-07-11"),
    ];
    for (days, text) in test_cases {
        let value: TimeFields = TimeFields::new(
            Nanotime::new(1),
            Microtime::new(2),
            Millitime::new(3),
            Date::new(*days),
            Duration::new(5),
        );
        let json: String = check_serde(&value);
        assert!(json.contains(&format!(r#""four":"{text}""#)), "{json}");
    }

    for text in [
        "2026-02-29",
        "2026-13-01",
        "2026-1-01",
        "10000-01-01",
        "+2026-01-01",
        "-5877641-06-22",
        "2026-11-22T00:00",
        "01970-01-01",
        "+010000-01-01",
        "+12345678-01-01",
        "+9000000000000000000-01-01",
        "+6212172792230574400-03-01",
    ] {
        let json: String =
            format!(r#"{{"one":"1","two":"2","three":"3","four":"{text}","five":"5"}}"#);
        assert!(from_json::<TimeFields>(&json).is_err(), "{text}");
    }
}

#[test]
fn general() {
    let value: GeneralFields = GeneralFields::new(true, uuid(), 'é', "text".to_string());
    assert_eq!(
        check_serde(&value),
        format!(
            r#"{{"one":true,"two":"{}","three":"é","four":"text"}}"#,
            uuid()
        )
    );
}

#[test]
fn lists() {
    // bytes are base-64 text
    let value: ListFields = ListFields::new(
        [1, 2, 3],
        vec![0xFF, 0],
        BTreeMap::from([("a".to_string(), 1), ("b".to_string(), 2)]),
    );
    assert_eq!(
        check_serde(&value),
        r#"{"one":"AQID","two":"/wA=","three":{"a":1,"b":2}}"#
    );
    assert_eq!(
        yaml(&value),
        "one: AQID\ntwo: /wA=\nthree:\n  a: 1\n  b: 2\n"
    );

    let test_cases: &[(&str, bool)] = &[
        (r#"{"one":"AQID","two":"","three":{}}"#, true),
        (r#"{"one":"AQI=","two":"","three":{}}"#, false),
        (r#"{"one":"AQIDBA==","two":"","three":{}}"#, false),
        (r#"{"one":"AQID","two":"/w","three":{}}"#, false),
        (r#"{"one":"AQID","two":"/x==","three":{}}"#, false),
        (r#"{"one":"AQID","two":"","three":{"a":1,"a":2}}"#, false),
    ];
    for (json, is_valid) in test_cases {
        assert_eq!(from_json::<ListFields>(json).is_ok(), *is_valid, "{json}");
    }
}

#[test]
fn maps() {
    // a map whose key isn't text or an integer is a list of its entries in a text format
    let point: Point = Point::new(1, 2);
    let special: SpecialTypes = SpecialTypes::new(Uuid::nil(), "s".to_string());
    let value: MapFields = MapFields::new(
        BTreeMap::from([(1, u64::MAX)]),
        BTreeMap::from([("k".to_string(), "v".to_string())]),
        BTreeMap::from([(point, special.clone())]),
        BTreeMap::from([(vec![1], vec!["a".to_string()])]),
        BTreeMap::from([(1, BTreeMap::from([(2, true)]))]),
        Some(BTreeMap::from([(
            uuid(),
            [Float32::new(1.0), Float32::new(f32::NAN)],
        )])),
        BTreeMap::from([(7, Empty::new())]),
    );
    assert_eq!(
        check_serde(&value),
        format!(
            concat!(
                r#"{{"one":{{"1":"18446744073709551615"}},"two":{{"k":"v"}},"#,
                r#""three":[[{{"x":1,"y":2}},{{"one":"{}","two":"s"}}]],"four":[["AQ==",["a"]]],"#,
                r#""five":{{"1":{{"2":true}}}},"six":{{"{}":[1.0,"NaN"]}},"seven":{{"7":{{}}}}}}"#
            ),
            Uuid::nil(),
            uuid()
        )
    );
}

#[test]
fn sets() {
    // a set is a list of its elements, in their order
    let value: SetFields = SetFields::new(
        BTreeSet::from([2, 1]),
        BTreeSet::from(["b".to_string(), "a".to_string()]),
        BTreeSet::from([Point::new(1, 2)]),
        BTreeSet::from([vec![1]]),
        BTreeSet::from([BTreeSet::from([3])]),
        None,
        BTreeSet::from([Empty::new()]),
        BTreeSet::from([true]),
    );
    assert_eq!(
        check_serde(&value),
        concat!(
            r#"{"one":[1,2],"two":["a","b"],"three":[{"x":1,"y":2}],"four":["AQ=="],"#,
            r#""five":[[3]],"seven":[{}],"eight":[true]}"#
        )
    );

    // a set is read in any order, but an element is only in it once
    let json: &str = concat!(
        r#"{"one":[2,1],"two":["b","a"],"three":[{"x":1,"y":2}],"four":["AQ=="],"#,
        r#""five":[[3]],"seven":[{}],"eight":[true]}"#
    );
    assert_eq!(from_json::<SetFields>(json).unwrap(), value);
    let json: String = json.replace(r#""one":[2,1]"#, r#""one":[2,2]"#);
    assert!(from_json::<SetFields>(&json).is_err());
}

#[test]
fn optional_fields() {
    // an absent field is left out of a text format, and a `null` field is absent
    let value: OptionalIntegerFields = OptionalIntegerFields::new(
        None,
        Some(2),
        None,
        Some(u64::MAX),
        None,
        None,
        None,
        None,
        None,
        None,
    );
    assert_eq!(
        check_serde(&value),
        r#"{"two":2,"four":"18446744073709551615"}"#
    );
    assert_eq!(
        from_json::<OptionalIntegerFields>(r#"{"one":null,"two":2,"four":"18446744073709551615"}"#)
            .unwrap(),
        value
    );
    let absent: OptionalIntegerFields =
        OptionalIntegerFields::new(None, None, None, None, None, None, None, None, None, None);
    assert_eq!(check_serde(&absent), "{}");
}

#[test]
fn nested() {
    let special: SpecialTypes = SpecialTypes::new(uuid(), "s".to_string());
    let value: StructFields =
        StructFields::new(Point::new(1, 2), None, special.clone(), Some(special));
    check_serde(&value);
    check_serde(&NamedFields::new(GeneralFields::new(
        false,
        Uuid::nil(),
        'a',
        String::default(),
    )));
    assert_eq!(check_serde(&Empty::new()), "{}");
}

#[test]
fn boxed() {
    let value: BoxedFields = BoxedFields::new(
        Box::new(BoxPoint::new(1, -2)),
        Some(Box::new(BoxPoint::new(3, 4))),
        Box::new([1, 2, 3]),
        None,
        BoxColor::Red,
    );
    assert_eq!(
        check_serde(&value),
        r#"{"one":{"x":1,"y":-2},"two":{"x":3,"y":4},"three":[1,2,3],"five":"Red"}"#
    );

    let node: Node = Node::new(1, Some(Box::new(Node::new(2, None))));
    assert_eq!(check_serde(&node), r#"{"value":1,"next":{"value":2}}"#);
    check_serde(&Fork::new(
        1,
        Some(Box::new([Fork::new(2, None), Fork::new(3, None)])),
    ));
}

#[test]
fn optional_values() {
    // an absent value is `null`, and a map with optional keys is a list of its entries in a text
    // format
    let value: OptionalValues = OptionalValues::new(
        vec![Some(1), None],
        [None, Some("a".to_string()), None],
        BTreeMap::from([(None, Some("b".to_string())), (Some(2), None)]),
        Some(Some(4)),
        None,
        vec![Some(Color::Green), None],
        vec![None, Some(Shape::Circle(7))],
        [Some(true), None],
    );
    assert_eq!(
        check_serde(&value),
        concat!(
            r#"{"one":[1,null],"two":[null,"a",null],"three":[[null,"b"],[2,null]],"four":4,"#,
            r#""six":["Green",null],"seven":[null,{"Circle":7}],"eight":[true,null]}"#
        )
    );

    // a field of an optional type is `null` when it is present without a value
    let value: OptionalValues = value.with_four(Some(None)).with_five(Some(None));
    let json: String = support::json(&value);
    assert!(json.contains(r#""four":null,"five":null"#), "{json}");
    assert_eq!(from_json::<OptionalValues>(&json).unwrap(), value);
}

#[test]
fn runtime_types() {
    // a runtime type has serde's traits in its own form, so a type of the program can hold it
    assert_eq!(
        serde_json::to_string(&Date::new(0)).unwrap(),
        r#""1970-01-01""#
    );
    assert_eq!(
        serde_json::from_str::<Date>(r#""1970-01-01""#).unwrap(),
        Date::new(0)
    );
    assert_eq!(
        serde_json::to_string(&Nanotime::new(-1)).unwrap(),
        r#""-1""#
    );
    assert_eq!(serde_json::to_string(&Float32::new(1.5)).unwrap(), "1.5");
    assert_eq!(
        serde_json::from_str::<Float64>("2.5").unwrap(),
        Float64::new(2.5)
    );
}

#[test]
fn hardening_and_edge_cases() {
    // Quoted integer fields reject a leading `+`, matching `BigInt` and `Fixed`.
    for (field, value) in [
        ("four", r#""+4""#),
        ("five", r#""+5""#),
        ("nine", r#""+9""#),
        ("ten", r#""+10""#),
    ] {
        let json: String = r#"{"one":1,"two":2,"three":3,"four":"4","five":"5","six":6,"seven":7,"eight":8,"nine":"9","ten":"10"}"#
            .replace(
                &format!(r#""{field}":"{}""#, &value[2..value.len() - 1]),
                &format!(r#""{field}":{value}"#),
            );
        assert!(from_json::<IntegerFields>(&json).is_err(), "json: {json}");
    }

    // Repeating an optional field is rejected even when one or both values are `null`.
    for json in [
        r#"{"one":1,"one":null}"#,
        r#"{"one":null,"one":1}"#,
        r#"{"one":null,"one":null}"#,
    ] {
        assert!(
            from_json::<OptionalIntegerFields>(json).is_err(),
            "json: {json}"
        );
    }

    // Struct sequence deserialization rejects trailing elements for both non-empty and empty structs.
    assert_eq!(from_json::<Point>("[1,2]").unwrap(), Point::new(1, 2));
    assert!(from_json::<Point>("[1,2,3]").is_err());
    assert_eq!(from_json::<Empty>("[]").unwrap(), Empty::new());
    assert!(from_json::<Empty>("[1]").is_err());

    let cbor_point_ok: &[u8] = &[0x82, 0x01, 0x02];
    assert_eq!(
        ciborium::from_reader::<Point, _>(cbor_point_ok).unwrap(),
        Point::new(1, 2)
    );
    let cbor_point_extra: &[u8] = &[0x83, 0x01, 0x02, 0x03];
    assert!(ciborium::from_reader::<Point, _>(cbor_point_extra).is_err());
    let cbor_point_indef_extra: &[u8] = &[0x9f, 0x01, 0x02, 0x03, 0xff];
    assert!(ciborium::from_reader::<Point, _>(cbor_point_indef_extra).is_err());
    let cbor_empty_ok: &[u8] = &[0x80];
    assert_eq!(
        ciborium::from_reader::<Empty, _>(cbor_empty_ok).unwrap(),
        Empty::new()
    );
    let cbor_empty_extra: &[u8] = &[0x81, 0x01];
    assert!(ciborium::from_reader::<Empty, _>(cbor_empty_extra).is_err());

    // CBOR indefinite-length empty array for `Option<Option<T>>` does not consume past `Break`.
    let cbor_optional_values: Vec<u8> = vec![
        0x88, 0x80, 0x83, 0xf6, 0xf6, 0xf6, 0xa0, 0x9f, 0xff, 0x81, 0x62, b'o', b'k', 0x80, 0x80,
        0x82, 0xf6, 0xf6,
    ];
    let decoded: OptionalValues = ciborium::from_reader(cbor_optional_values.as_slice()).unwrap();
    assert_eq!(decoded.four(), None);
    assert_eq!(decoded.five(), Some(&Some("ok".to_string())));

    // Oversized `[T; N]` and `[u8; N]` inputs fail with the exact expected length.
    let big_arr: String = format!(
        r#"{{"one":{{"x":1,"y":2}},"three":[{}],"five":"Red"}}"#,
        vec!["1"; 100].join(",")
    );
    let err: String = from_json::<BoxedFields>(&big_arr).unwrap_err().to_string();
    assert!(err.contains("length 3"), "unexpected error: {err}");

    let big_b64: String = format!(r#"{{"one":"{}","two":"","three":{{}}}}"#, "A".repeat(4000));
    let err: String = from_json::<ListFields>(&big_b64).unwrap_err().to_string();
    assert!(err.contains("length 3"), "unexpected error: {err}");

    let cbor_bytes_too_long: &[u8] = &[0x83, 0x44, 1, 2, 3, 4, 0x40, 0xa0];
    assert!(ciborium::from_reader::<ListFields, _>(cbor_bytes_too_long).is_err());
    let cbor_seq_too_long: &[u8] = &[0x83, 0x84, 1, 2, 3, 4, 0x40, 0xa0];
    assert!(ciborium::from_reader::<ListFields, _>(cbor_seq_too_long).is_err());
}
