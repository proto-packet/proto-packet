#[macro_use]
mod support;

use proto_packet::Error;
use proto_packet::build::{List, Map, Set};
use proto_packet::io::{BigIntRef, ListRef, encode_to_vec};
use proto_packet::types::BigInt;
use proto_packet_test::numbers::big_ints::{
    BigIntCase, BigIntCaseBuf, BigIntCaseRef, BigIntCaseView, BigIntFields, BigIntFieldsBuf,
    BigIntFieldsBuilder, BigIntFieldsRef, BigIntFieldsView, BigIntMessage, BigIntMessageBuf,
    BigIntMessageRef, BigIntMessageView,
};
use std::collections::{BTreeMap, BTreeSet};
use support::{check_serde, from_json, join, s};

/// Creates the integer of the decimal `text`.
fn int(text: &str) -> BigInt {
    text.parse().unwrap()
}

/// The integers at the edges of their bytes, and a large one.
fn edges() -> [BigInt; 9] {
    [
        BigInt::from(0),
        BigInt::from(-1),
        BigInt::from(127),
        BigInt::from(128),
        BigInt::from(-128),
        BigInt::from(-129),
        BigInt::from(u128::MAX),
        BigInt::from(i128::MIN),
        int("-123456789012345678901234567890123456789012345678901234567890"),
    ]
}

#[test]
fn encoding() {
    // a `bigint` is its fewest little-endian two's complement bytes, and 0 has none
    let test_cases: &[(BigInt, &[u8])] = &[
        (BigInt::from(0), &[]),
        (BigInt::from(1), &[0x01]),
        (BigInt::from(-1), &[0xFF]),
        (BigInt::from(127), &[0x7F]),
        (BigInt::from(128), &[0x80, 0x00]),
        (BigInt::from(-128), &[0x80]),
        (BigInt::from(-129), &[0x7F, 0xFF]),
        (BigInt::from(255u8), &[0xFF, 0x00]),
        (BigInt::from(256), &[0x00, 0x01]),
        (BigInt::from(-256), &[0x00, 0xFF]),
        (BigInt::from(i64::MIN), &[0, 0, 0, 0, 0, 0, 0, 0x80]),
        (
            BigInt::from(u64::MAX),
            &[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00],
        ),
    ];
    for (value, bytes) in test_cases {
        assert_eq!(encode_to_vec(value).unwrap(), *bytes, "{value}");
        assert_eq!(BigIntRef::new(bytes).unwrap().decode(), *value, "{value}");
        assert_eq!(BigInt::from_signed_bytes(bytes), *value, "{value}");
    }

    // more bytes than the fewest are rejected
    let invalid: [&[u8]; 6] = [
        &[0x00],
        &[0x7F, 0x00],
        &[0xFF, 0xFF],
        &[0x80, 0xFF],
        &[0x01, 0x00, 0x00],
        &[0x00, 0x00],
    ];
    for bytes in invalid {
        assert_eq!(
            BigIntRef::validate(bytes),
            Err(Error::InvalidBigInt),
            "{bytes:?}"
        );
        assert_eq!(
            BigInt::from_bytes(bytes.to_vec()),
            Err(Error::InvalidBigInt)
        );
    }
    assert_eq!(
        BigInt::from_signed_bytes(&[0x7F, 0x00, 0x00]),
        BigInt::from(127)
    );
    assert_eq!(BigInt::from_signed_bytes(&[0xFF, 0xFF]), BigInt::from(-1));
}

#[test]
fn integers() {
    // the primitive integers, and back when they fit
    assert_eq!(BigInt::from(i128::MIN).to_i128(), Some(i128::MIN));
    assert_eq!(BigInt::from(u128::MAX).to_u128(), Some(u128::MAX));
    assert_eq!(BigInt::from(u128::MAX).to_i128(), None);
    assert_eq!(BigInt::from(-1).to_u128(), None);
    assert_eq!(BigInt::from(-1).to_i64(), Some(-1));
    assert_eq!(BigInt::from(u64::MAX).to_u64(), Some(u64::MAX));
    assert_eq!(BigInt::from(u64::MAX).to_i64(), None);
    assert_eq!(
        int("340282366920938463463374607431768211456").to_u128(),
        None
    );

    // the decimal text
    let test_cases: &[(&str, &str)] = &[
        ("0", "0"),
        ("-0", "0"),
        ("007", "7"),
        ("-129", "-129"),
        (
            "340282366920938463463374607431768211455",
            "340282366920938463463374607431768211455",
        ),
        (
            "-170141183460469231731687303715884105728",
            "-170141183460469231731687303715884105728",
        ),
        (
            "1000000000000000000000000000000000000000000000",
            "1000000000000000000000000000000000000000000000",
        ),
    ];
    for (text, expected) in test_cases {
        assert_eq!(int(text).to_string(), *expected, "{text}");
    }
    assert_eq!(BigInt::from(i128::MIN).to_string(), i128::MIN.to_string());
    for text in ["", "-", "+1", "1.0", " 1", "1e3", "--1", "0x10"] {
        assert_eq!(
            text.parse::<BigInt>(),
            Err(Error::InvalidBigInt),
            "{text:?}"
        );
    }

    // it is ordered by number
    let ordered: Vec<BigInt> = [
        "-1000000000000000000000000000000",
        "-129",
        "-128",
        "-1",
        "0",
        "1",
        "127",
        "128",
        "255",
        "256",
        "1000000000000000000000000000000",
    ]
    .map(int)
    .to_vec();
    for pair in ordered.windows(2) {
        assert!(pair[0] < pair[1], "{pair:?}");
    }
}

#[test]
fn forms() {
    let values: [BigIntFields; 2] = [
        BigIntFields::new(
            BigInt::new(),
            None,
            Vec::default(),
            [BigInt::new(), BigInt::new()],
            BTreeSet::default(),
            BTreeMap::default(),
        ),
        BigIntFields::new(
            BigInt::from(-129),
            Some(BigInt::new()),
            edges().to_vec(),
            [BigInt::from(128), BigInt::from(-1)],
            BTreeSet::from(edges()),
            edges().into_iter().zip(edges().into_iter().rev()).collect(),
        ),
    ];
    for value in &values {
        check_forms!(
            value,
            BigIntFields,
            BigIntFieldsRef,
            BigIntFieldsBuf,
            BigIntFieldsView
        );
    }
    let message: BigIntMessage = BigIntMessage::default()
        .with_one(Some(BigInt::new()))
        .with_two(Some(edges().to_vec()))
        .with_three(Some(BTreeMap::from([
            (BigInt::from(-1), s("minus one")),
            (BigInt::from(u128::MAX), s("max")),
        ])));
    check_forms!(
        &message,
        BigIntMessage,
        BigIntMessageRef,
        BigIntMessageBuf,
        BigIntMessageView
    );
    for edge in edges() {
        check_forms!(
            &BigIntCase::Value(edge),
            BigIntCase,
            BigIntCaseRef,
            BigIntCaseBuf,
            BigIntCaseView
        );
    }
    check_forms!(
        &BigIntCase::List(edges().to_vec()),
        BigIntCase,
        BigIntCaseRef,
        BigIntCaseBuf,
        BigIntCaseView
    );

    // a `bigint` case is its bytes after the tag
    assert_eq!(
        encode!(&BigIntCase::Value(BigInt::from(-129))),
        join(&[&[1, 0], &[0x7F, 0xFF]])
    );
}

#[test]
fn builders() {
    // a builder borrows its integers
    let one: BigInt = BigInt::from(-129);
    let three: [&BigInt; 2] = [&one, &one];
    let four: [&BigInt; 2] = [&one, &one];
    let five: [BigInt; 2] = [BigInt::from(1), BigInt::from(2)];
    let six: [(BigInt, &BigInt); 1] = [(BigInt::new(), &one)];
    let builder: BigIntFieldsBuilder<'_> = BigIntFieldsBuilder {
        one: &one,
        two: Some(&one),
        three: List::from(&three),
        four: &four,
        five: Set::from(&five),
        six: Map::from(&six),
    };
    let native: BigIntFields = BigIntFields::new(
        one.clone(),
        Some(one.clone()),
        vec![one.clone(), one.clone()],
        [one.clone(), one.clone()],
        BTreeSet::from(five.clone()),
        BTreeMap::from([(BigInt::new(), one.clone())]),
    );
    check_builder!(&builder, &native);
}

#[test]
fn validation() {
    // more bytes than the fewest are rejected wherever they are
    let is_invalid = |result: Result<(), Error>| result == Err(Error::InvalidBigInt);
    assert!(is_invalid(BigIntCaseRef::validate(&[1, 0, 0x00])));
    assert!(is_invalid(BigIntCaseRef::validate(&[1, 0, 0x7F, 0x00])));
    assert!(is_invalid(BigIntCaseRef::validate(&[1, 0, 0xFF, 0xFF])));
    let list: Vec<u8> = encode_to_vec(&vec![BigInt::from(1), BigInt::from(2)]).unwrap();
    let last: usize = list.len() - 1;
    let mut invalid: Vec<u8> = list.clone();
    invalid[last] = 0;
    assert!(is_invalid(ListRef::<BigInt>::validate(&invalid)));

    // a message field
    let mut message: Vec<u8> = encode!(&BigIntMessage::default().with_one(Some(BigInt::from(1))));
    let last: usize = message.len() - 1;
    message[last] = 0;
    assert!(is_invalid(BigIntMessageRef::validate(&message)));
}

#[test]
fn serde() {
    // a `bigint` is its decimal text, and it is a text key
    let message: BigIntMessage = BigIntMessage::default()
        .with_one(Some(BigInt::from(-129)))
        .with_two(Some(vec![BigInt::new(), BigInt::from(u128::MAX)]))
        .with_three(Some(BTreeMap::from([(BigInt::from(7), s("seven"))])));
    assert_eq!(
        check_serde(&message),
        r#"{"one":"-129","two":["0","340282366920938463463374607431768211455"],"three":{"7":"seven"}}"#
    );

    // an integer number is read too
    assert_eq!(from_json::<BigInt>("-5").unwrap(), BigInt::from(-5));
    for json in [r#""1.5""#, r#""""#, "1.5", r#""+1""#] {
        assert!(from_json::<BigInt>(json).is_err(), "json: {json}");
    }

    // in a binary format a `bigint` is its encoding, which has the fewest bytes
    let bytes: Vec<u8> = postcard::to_stdvec(&BigInt::from(-129)).unwrap();
    assert_eq!(
        postcard::from_bytes::<BigInt>(&bytes),
        Ok(BigInt::from(-129))
    );
    assert!(postcard::from_bytes::<BigInt>(&[2, 0x7F, 0x00]).is_err());
}

#[test]
fn longest_text() {
    if cfg!(miri) {
        return;
    }

    // an integer of up to 4,300 digits has a text in a text format
    let nines: String = "9".repeat(4_300);
    for text in [nines.clone(), format!("-{nines}")] {
        check_forms!(
            &BigIntCase::Value(int(text.as_str())),
            BigIntCase,
            BigIntCaseRef,
            BigIntCaseBuf,
            BigIntCaseView
        );
    }

    // a longer one is only in a binary format
    let longer: BigInt = int(format!("1{}", "0".repeat(4_300)).as_str());
    assert!(serde_json::to_string(&longer).is_err());
    let bytes: Vec<u8> = postcard::to_stdvec(&longer).unwrap();
    assert_eq!(postcard::from_bytes::<BigInt>(&bytes), Ok(longer));
}

#[test]
fn large_decimal_round_trips() {
    // Leading zeros are trimmed before base conversion.
    let zero_count: usize = if cfg!(miri) { 1_000 } else { 100_000 };
    assert_eq!(
        int(&format!("{}42", "0".repeat(zero_count))),
        BigInt::from(42)
    );
    assert_eq!(
        int(&format!("-{}42", "0".repeat(zero_count))),
        BigInt::from(-42)
    );

    // Round-trip across schoolbook, Karatsuba, Knuth, and Newton-Raphson thresholds.
    let sizes: &[usize] = if cfg!(miri) {
        &[350]
    } else {
        &[255, 256, 257, 350, 512, 1_000, 5_000, 20_000]
    };
    for &digits in sizes {
        let pow10: String = format!("1{}", "0".repeat(digits));
        let nines: String = "9".repeat(digits);
        let pattern: String = "1234567890987654321".chars().cycle().take(digits).collect();
        let samples: Vec<String> = if cfg!(miri) {
            vec![pow10, format!("-{nines}"), pattern]
        } else {
            vec![
                pow10.clone(),
                format!("-{pow10}"),
                nines.clone(),
                format!("-{nines}"),
                pattern.clone(),
                format!("-{pattern}"),
            ]
        };
        for text in samples {
            let parsed: BigInt = int(text.as_str());
            assert_eq!(parsed.to_string(), text, "digits={digits}");
            let encoded: Vec<u8> = encode_to_vec(&parsed).unwrap();
            assert_eq!(BigInt::from_bytes(encoded).unwrap(), parsed);
        }
    }
}
