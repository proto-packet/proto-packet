#[macro_use]
mod support;

use proto_packet::Error;
use proto_packet::io::ListRef;
use proto_packet::types::{Fixed64, Fixed128};
use proto_packet_test::numbers::fixed::{
    FixedCase, FixedCaseBuf, FixedCaseRef, FixedCaseView, FixedFields, FixedFieldsBuf,
    FixedFieldsRef, FixedFieldsView, FixedMessage, FixedMessageBuf, FixedMessageRef,
    FixedMessageView, Prices, PricesBuf, PricesRef, PricesView,
};
use std::collections::{BTreeMap, BTreeSet};
use support::{check_serde, from_json, join, s};

/// A price, a decimal of 10 digits with 2 after the point.
type Price = Fixed64<10, 2>;

/// Creates the price of the `text`.
fn price(text: &str) -> Price {
    text.parse().unwrap()
}

/// Creates the fields with every decimal 0 and every collection empty.
fn zeros() -> FixedFields {
    FixedFields::new(
        Fixed64::ZERO,
        Fixed128::ZERO,
        Fixed128::ZERO,
        Fixed64::ZERO,
        None,
        Vec::default(),
        [Fixed128::ZERO; 2],
        BTreeSet::default(),
        BTreeMap::default(),
        Vec::default(),
    )
}

/// The largest scaled integer of 38 digits.
const MAX_38: i128 = 10i128.pow(38) - 1;

#[test]
fn decimals() {
    // a decimal is a scaled integer of at most `P` digits
    assert_eq!(Price::MAX_SCALED, 9_999_999_999);
    assert_eq!(Fixed128::<38, 0>::MAX_SCALED, MAX_38);
    assert_eq!(Price::from_scaled(1250).map(Price::scaled), Some(1250));
    assert_eq!(
        Price::from_scaled(-9_999_999_999),
        Some(price("-99999999.99"))
    );
    assert_eq!(Price::from_scaled(10_000_000_000), None);
    assert_eq!(Fixed128::<38, 10>::from_scaled(MAX_38 + 1), None);
    assert_eq!(Fixed128::<38, 10>::from_scaled(-MAX_38 - 1), None);
    assert_eq!(Price::default(), Price::ZERO);
    assert_eq!(price("12.5").to_f64(), 12.5);

    // it is ordered by number
    assert!(price("-1.00") < price("-0.99"));
    assert!(price("-0.01") < price("0"));
    assert!(price("0.99") < price("1"));
}

#[test]
fn text() {
    // the text has exactly `S` digits after the point, and one `0` before it at least
    let test_cases: &[(i64, &str)] = &[
        (0, "0.00"),
        (1250, "12.50"),
        (-5, "-0.05"),
        (-100, "-1.00"),
        (9_999_999_999, "99999999.99"),
        (-9_999_999_999, "-99999999.99"),
    ];
    for (scaled, text) in test_cases {
        let value: Price = Price::from_scaled(*scaled).unwrap();
        assert_eq!(value.to_string(), *text, "{scaled}");
        assert_eq!(price(text), value, "{text}");
    }
    assert_eq!(
        Fixed64::<5, 0>::from_scaled(-12).unwrap().to_string(),
        "-12"
    );
    assert_eq!(
        Fixed128::<38, 38>::from_scaled(-MAX_38)
            .unwrap()
            .to_string(),
        format!("-0.{}", "9".repeat(38))
    );
    assert_eq!(
        Fixed128::<38, 0>::from_scaled(MAX_38).unwrap().to_string(),
        "9".repeat(38)
    );

    // fewer digits after the point are read too, and no rounding is done
    let test_cases: &[(&str, Option<i64>)] = &[
        ("12", Some(1200)),
        ("12.5", Some(1250)),
        ("-0", Some(0)),
        ("-0.00", Some(0)),
        ("007.10", Some(710)),
        ("12.505", None),
        ("100000000", None),
        ("", None),
        ("-", None),
        ("12.", None),
        (".5", None),
        ("+1", None),
        ("1e2", None),
        (" 1", None),
        ("1-", None),
        ("1.2.3", None),
    ];
    for (text, scaled) in test_cases {
        assert_eq!(
            Price::from_text(text).map(Price::scaled),
            *scaled,
            "{text:?}"
        );
    }
    assert_eq!("1.5".parse::<Fixed64<5, 0>>(), Err(Error::InvalidFixed));
}

#[test]
fn forms() {
    let prices: Prices = Prices::new(price("9.99"), price("99999999.99"));
    check_forms!(&prices, Prices, PricesRef, PricesBuf, PricesView);
    let values: [FixedFields; 2] = [
        zeros(),
        FixedFields::new(
            Fixed64::from_scaled(-999_999_999_999_999_999).unwrap(),
            Fixed128::from_scaled(9_999_999_999_999_999_999).unwrap(),
            Fixed128::from_scaled(-MAX_38).unwrap(),
            Fixed64::from_scaled(9).unwrap(),
            Some(price("-0.01")),
            vec![price("1"), price("-99999999.99")],
            [
                Fixed128::from_scaled(10i128.pow(30) - 1).unwrap(),
                Fixed128::ZERO,
            ],
            BTreeSet::from(["-99999", "0", "99999"].map(|text: &str| text.parse().unwrap())),
            BTreeMap::from([(price("0.01"), "-1.00001".parse().unwrap())]),
            vec![prices, Prices::new(price("-1"), price("1"))],
        ),
    ];
    for value in &values {
        check_forms!(
            value,
            FixedFields,
            FixedFieldsRef,
            FixedFieldsBuf,
            FixedFieldsView
        );
    }
    let message: FixedMessage = FixedMessage::default()
        .with_one(Some(price("-12.34")))
        .with_two(Some(Fixed128::from_scaled(MAX_38).unwrap()))
        .with_three(Some(BTreeMap::from([
            (price("2"), s("two")),
            (price("-2"), s("minus two")),
        ])));
    check_forms!(
        &message,
        FixedMessage,
        FixedMessageRef,
        FixedMessageBuf,
        FixedMessageView
    );
    for case in [
        FixedCase::Small(price("99999999.99")),
        FixedCase::Large(Fixed128::from_scaled(-MAX_38).unwrap()),
    ] {
        check_forms!(&case, FixedCase, FixedCaseRef, FixedCaseBuf, FixedCaseView);
    }

    // a decimal of at most 18 digits is a little-endian `i64`, and of more an `i128`
    assert_eq!(
        encode!(&FixedCase::Small(price("12.50"))),
        join(&[&[1, 0], &1250i64.to_le_bytes()])
    );
    assert_eq!(
        encode!(&FixedCase::Large("-1".parse().unwrap())),
        join(&[&[2, 0], &(-10_000_000_000i128).to_le_bytes()])
    );
}

#[test]
fn validation() {
    // a scaled integer of more than `P` digits is rejected wherever it is
    let is_invalid = |result: Result<(), Error>| result == Err(Error::InvalidFixed);
    let one: [u8; 8] = 100i64.to_le_bytes();
    for scaled in [10_000_000_000i64, -10_000_000_000, i64::MIN] {
        let bad: [u8; 8] = scaled.to_le_bytes();
        assert!(
            is_invalid(PricesRef::validate(&join(&[&one, &bad]))),
            "{scaled}"
        );
        assert!(is_invalid(ListRef::<Price>::validate(&bad)), "{scaled}");
        assert!(
            is_invalid(ListRef::<Prices>::validate(&join(&[
                &one, &one, &bad, &one
            ]))),
            "{scaled}"
        );
        assert!(
            is_invalid(FixedCaseRef::validate(&join(&[&[1, 0], &bad]))),
            "{scaled}"
        );
    }
    for scaled in [MAX_38 + 1, -MAX_38 - 1, i128::MAX] {
        let bad: [u8; 16] = scaled.to_le_bytes();
        assert!(
            is_invalid(FixedCaseRef::validate(&join(&[&[2, 0], &bad]))),
            "{scaled}"
        );
    }

    // the fields of a struct
    let bytes: Vec<u8> = encode!(&zeros());
    let test_cases: &[(usize, &[u8])] = &[
        (0, &(10i64.pow(18)).to_le_bytes()),
        (8, &(10i128.pow(19)).to_le_bytes()),
        (24, &(MAX_38 + 1).to_le_bytes()),
        (40, &10i64.to_le_bytes()),
    ];
    for (offset, bad) in test_cases {
        let mut invalid: Vec<u8> = bytes.clone();
        invalid[*offset..offset + bad.len()].copy_from_slice(bad);
        assert!(
            is_invalid(FixedFieldsRef::validate(&invalid)),
            "offset: {offset}"
        );
    }
}

#[test]
fn serde() {
    // a decimal is its text, and it is a text key
    let message: FixedMessage = FixedMessage::default()
        .with_one(Some(price("-0.5")))
        .with_two(Some(Fixed128::from_scaled(MAX_38).unwrap()))
        .with_three(Some(BTreeMap::from([(price("2"), s("two"))])));
    assert_eq!(
        check_serde(&message),
        format!(
            r#"{{"one":"-0.50","two":"{}","three":{{"2.00":"two"}}}}"#,
            "9".repeat(38)
        )
    );

    // shorter text and an integer are read, and a float number or more digits aren't
    assert_eq!(from_json::<Price>(r#""7.5""#).unwrap(), price("7.50"));
    assert_eq!(from_json::<Price>("-7").unwrap(), price("-7.00"));
    for json in [
        r#""7.555""#,
        "7.5",
        r#""1000000000""#,
        "10000000000",
        r#""x""#,
    ] {
        assert!(from_json::<Price>(json).is_err(), "json: {json}");
    }

    // in a binary format a decimal is its scaled integer, which has at most `P` digits
    let bytes: Vec<u8> = postcard::to_stdvec(&1250i64).unwrap();
    assert_eq!(postcard::from_bytes::<Price>(&bytes), Ok(price("12.50")));
    assert_eq!(postcard::to_stdvec(&price("12.50")).unwrap(), bytes);
    let bytes: Vec<u8> = postcard::to_stdvec(&10_000_000_000i64).unwrap();
    assert!(postcard::from_bytes::<Price>(&bytes).is_err());
}

/// Minimal human-readable deserializer that delivers a `u128` or `i128` directly.
enum WideIntDeserializer {
    Unsigned(u128),
    Signed(i128),
}

impl<'de> proto_packet::serde::Deserializer<'de> for WideIntDeserializer {
    type Error = proto_packet::serde::de::value::Error;

    fn deserialize_any<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: proto_packet::serde::de::Visitor<'de>,
    {
        match self {
            Self::Unsigned(value) => visitor.visit_u128(value),
            Self::Signed(value) => visitor.visit_i128(value),
        }
    }

    fn is_human_readable(&self) -> bool {
        true
    }

    proto_packet::serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct newtype_struct seq tuple
        tuple_struct map struct enum identifier ignored_any
    }
}

#[test]
fn leading_zeros_and_wide_integers() {
    let zeros: usize = if cfg!(miri) { 5_000 } else { 100_000 };
    assert_eq!(
        Price::from_text(&format!("{}12.5", "0".repeat(zeros))),
        Some(price("12.50"))
    );
    assert_eq!(
        Fixed128::<38, 0>::from_text(&format!("-{}{}", "0".repeat(zeros), "9".repeat(38))),
        Some(Fixed128::from_scaled(-MAX_38).unwrap())
    );

    use proto_packet::serde::Deserialize;
    assert_eq!(
        Fixed128::<38, 0>::deserialize(WideIntDeserializer::Unsigned(MAX_38 as u128)).unwrap(),
        Fixed128::from_scaled(MAX_38).unwrap()
    );
    assert_eq!(
        Fixed128::<38, 0>::deserialize(WideIntDeserializer::Signed(-MAX_38)).unwrap(),
        Fixed128::from_scaled(-MAX_38).unwrap()
    );
    assert!(
        Fixed128::<38, 0>::deserialize(WideIntDeserializer::Unsigned(MAX_38 as u128 + 1)).is_err()
    );
    assert!(Fixed128::<38, 0>::deserialize(WideIntDeserializer::Signed(i128::MIN)).is_err());
    assert_eq!(
        Fixed128::<38, 2>::deserialize(WideIntDeserializer::Unsigned(123)).unwrap(),
        Fixed128::from_scaled(12_300).unwrap()
    );
    assert_eq!(
        Fixed128::<38, 2>::deserialize(WideIntDeserializer::Signed(-123)).unwrap(),
        Fixed128::from_scaled(-12_300).unwrap()
    );
    assert_eq!(
        Price::deserialize(WideIntDeserializer::Unsigned(123)).unwrap(),
        price("123.00")
    );
    assert!(Price::deserialize(WideIntDeserializer::Unsigned(u128::MAX)).is_err());
    assert!(Price::deserialize(WideIntDeserializer::Signed(i128::MIN)).is_err());
}
