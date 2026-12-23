#[macro_use]
mod support;

use proto_packet_test::structs::nested::Point;
use proto_packet_test::variants::empty_cases::{Signal, Value};
use proto_packet_test::variants::fields::VariantFields;
use proto_packet_test::variants::optional_cases::GeneralCases;
use proto_packet_test::variants::shapes::{Empty, Shape, ShapeTwo};
use support::{check_serde, from_json, yaml};

#[test]
fn cases() {
    // a variant is a map of the name of its case to its value
    let test_cases: &[(Shape, &str)] = &[
        (Shape::Circle(5), r#"{"Circle":5}"#),
        (
            Shape::Square(Point::new(1, 2)),
            r#"{"Square":{"x":1,"y":2}}"#,
        ),
        (Shape::Text("a".to_string()), r#"{"Text":"a"}"#),
        (Shape::Flag(false), r#"{"Flag":false}"#),
    ];
    for (value, json) in test_cases {
        assert_eq!(check_serde(value), *json, "{value:?}");
    }
    assert_eq!(yaml(&Shape::Circle(5)), "Circle: 5\n");
    assert_eq!(
        yaml(&Shape::Square(Point::new(1, 2))),
        "Square:\n  x: 1\n  y: 2\n"
    );

    let test_cases: &[&str] = &[
        "{}",
        r#"{"Circle":1,"Text":"a"}"#,
        r#"{"Round":1}"#,
        r#"{"Circle":"1"}"#,
        r#""Circle""#,
        r#"{"0":"AQ=="}"#,
    ];
    for json in test_cases {
        assert!(from_json::<Shape>(json).is_err(), "json: {json}");
    }
}

#[test]
fn unrecognized() {
    // an unrecognized case is the text of its tag number and its encoded bytes
    let two: ShapeTwo = ShapeTwo::Polygon(vec![3, 4]);
    let bytes: Vec<u8> = encode!(&two);
    let value: Shape = Shape::decode_from_slice(&bytes).unwrap();
    let json: String = check_serde(&value);
    assert_eq!(json, r#"{"5":"AwAAAAQAAAA="}"#);
    assert_eq!(encode!(&from_json::<Shape>(&json).unwrap()), bytes);

    // a reader that knows the case decodes it
    assert_eq!(from_json::<ShapeTwo>(&json).unwrap(), two);
    assert_eq!(
        from_json::<ShapeTwo>(r#"{"1":"BQAAAA=="}"#).unwrap(),
        ShapeTwo::Circle(5)
    );
    assert!(from_json::<ShapeTwo>(r#"{"1":"BQAA"}"#).is_err());

    // a variant without cases has only unrecognized ones
    let value: Empty = Empty::decode_from_slice(&encode!(&Shape::Circle(5))).unwrap();
    assert_eq!(check_serde(&value), r#"{"1":"BQAAAA=="}"#);
}

#[test]
fn empty_cases() {
    // in a text format, a case without a value is its name
    let test_cases: &[(Value, &str)] = &[
        (Value::None, r#""None""#),
        (Value::Number(5), r#"{"Number":5}"#),
        (Value::Unknown, r#""Unknown""#),
    ];
    for (value, json) in test_cases {
        assert_eq!(check_serde(value), *json, "{value:?}");
    }
    assert_eq!(yaml(&Value::None), "None\n");
    assert_eq!(check_serde(&Signal::Stop), r#""Stop""#);

    // it is read as a map of its name to a unit value too, and by its tag number it has no bytes
    assert_eq!(from_json::<Value>(r#"{"None":null}"#).unwrap(), Value::None);
    assert_eq!(from_json::<Value>(r#"{"3":""}"#).unwrap(), Value::Unknown);

    let test_cases: &[&str] = &[
        r#""Number""#,
        r#""Stop""#,
        r#""1""#,
        r#"{"None":1}"#,
        r#"{"3":"AA=="}"#,
    ];
    for json in test_cases {
        assert!(from_json::<Value>(json).is_err(), "json: {json}");
    }
}

#[test]
fn optional_cases() {
    let test_cases: &[(GeneralCases, &str)] = &[
        (GeneralCases::One(None), r#"{"One":null}"#),
        (GeneralCases::One(Some(true)), r#"{"One":true}"#),
        (
            GeneralCases::Four(Some(String::default())),
            r#"{"Four":""}"#,
        ),
    ];
    for (value, json) in test_cases {
        assert_eq!(check_serde(value), *json, "{value:?}");
    }
}

#[test]
fn fields() {
    let value: VariantFields = VariantFields::new(Shape::Circle(1), None, 3);
    assert_eq!(check_serde(&value), r#"{"one":{"Circle":1},"three":3}"#);
    check_serde(&VariantFields::new(
        Shape::Text("t".to_string()),
        Some(Shape::Flag(true)),
        0,
    ));
}
