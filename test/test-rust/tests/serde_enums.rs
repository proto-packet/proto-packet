#[macro_use]
mod support;

use proto_packet_test::enums::colors::{Color, ColorTwo, Level};
use proto_packet_test::enums::fields::{EnumCollections, EnumFields, EnumMessage};
use std::collections::BTreeMap;
use std::num::NonZeroU16;
use support::{check_serde, from_json, yaml};

/// Gets the case of a `Color` with the `tag_number`.
fn color(tag_number: u16) -> Color {
    Color::from_tag_number(NonZeroU16::new(tag_number).unwrap())
}

#[test]
fn cases() {
    // a case is its name, & an unrecognized case is its tag number
    let test_cases: &[(Color, &str)] = &[
        (Color::Red, r#""Red""#),
        (Color::Blue, r#""Blue""#),
        (color(4), "4"),
        (color(u16::MAX), "65535"),
    ];
    for (value, json) in test_cases {
        assert_eq!(check_serde(value), *json, "{value:?}");
    }
    assert_eq!(yaml(&Color::Green), "Green\n");

    // a reader that knows a case reads it by its tag number
    assert_eq!(from_json::<ColorTwo>("4").unwrap(), ColorTwo::Alpha);
    assert_eq!(from_json::<Color>(r#""Alpha""#).ok(), None);

    let test_cases: &[(&str, Option<Level>)] = &[
        (r#""High""#, Some(Level::High)),
        (r#""300""#, Some(Level::High)),
        ("300", Some(Level::High)),
        (r#""high""#, None),
        ("0", None),
        ("65536", None),
        ("-1", None),
        (r#""0300""#, None),
    ];
    for (json, expected) in test_cases {
        assert_eq!(from_json::<Level>(json).ok(), *expected, "json: {json}");
    }
}

#[test]
fn fields() {
    let value: EnumFields = EnumFields::new(Color::Red, None, 3, Level::Max);
    assert_eq!(
        check_serde(&value),
        r#"{"one":"Red","three":3,"four":"Max"}"#
    );
    assert_eq!(yaml(&value), "one: Red\nthree: 3\nfour: Max\n");
    check_serde(&EnumFields::new(color(9), Some(Color::Blue), 0, Level::Low));
}

#[test]
fn collections() {
    // a case is the key of a map, by its name or its tag number
    let value: EnumCollections = EnumCollections::new(
        vec![Color::Red, color(7)],
        [Color::Green, Color::Blue, Color::Red],
        BTreeMap::from([(Level::Low, Color::Red), (Level::Max, color(5))]),
        Some([Level::High, Level::Low]),
    );
    assert_eq!(
        check_serde(&value),
        concat!(
            r#"{"one":["Red",7],"two":["Green","Blue","Red"],"#,
            r#""three":{"Low":"Red","Max":5},"four":["High","Low"]}"#
        )
    );

    let value: EnumMessage = EnumMessage::default()
        .with_one(Some(Color::Blue))
        .with_three(Some(BTreeMap::from([(color(8), Level::High)])));
    assert_eq!(
        check_serde(&value),
        r#"{"one":"Blue","three":{"8":"High"}}"#
    );
}
