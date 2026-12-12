#[macro_use]
mod support;

use proto_packet::Error;
use proto_packet::io::ListRef;
use proto_packet::types::{Float16, Float128};
use proto_packet_test::numbers::floats::{
    FloatCase, FloatCaseBuf, FloatCaseRef, FloatCaseView, FloatFields, FloatFieldsBuf,
    FloatFieldsRef, FloatFieldsView, FloatMessage, FloatMessageBuf, FloatMessageRef,
    FloatMessageView, Halves, HalvesBuf, HalvesRef, HalvesView, Quads, QuadsBuf, QuadsRef,
    QuadsView,
};
use std::collections::{BTreeMap, BTreeSet};
use support::{check_serde, from_json, join};

/// Creates the `f16` of the `bits`.
fn half(bits: u16) -> Float16 {
    Float16::from_bits(bits).unwrap()
}

/// Creates the `f128` of the `bits`.
fn quad(bits: u128) -> Float128 {
    Float128::from_bits(bits).unwrap()
}

/// Creates the `f128` of the `text`.
fn quad_text(text: &str) -> Float128 {
    Float128::from_text(text).unwrap()
}

/// The bits of the largest `f128`.
const QUAD_MAX: u128 = 0x7FFE_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF;

/// The bits of the `f128` 1.
const QUAD_ONE: u128 = 0x3FFF_0000_0000_0000_0000_0000_0000_0000;

/// The `f16` values at the edges: NaN, the infinities, the largest, a subnormal & 0.
fn half_edges() -> [Float16; 8] {
    [
        Float16::NAN,
        Float16::INFINITY,
        Float16::NEG_INFINITY,
        half(0x7BFF),
        half(0x0001),
        half(0x03FF),
        half(0x0000),
        half(0xBC00),
    ]
}

/// The `f128` values at the edges: NaN, the infinities, the largest, a subnormal & 0.
fn quad_edges() -> [Float128; 8] {
    [
        Float128::NAN,
        Float128::INFINITY,
        Float128::NEG_INFINITY,
        quad(QUAD_MAX),
        quad(1),
        quad(0x0000_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF),
        quad(0),
        quad(QUAD_ONE | 1 << 127),
    ]
}

#[test]
fn half_conversions() {
    // the nearest `f16`, with ties to even
    let test_cases: &[(f64, u16)] = &[
        (1.0, 0x3C00),
        (-2.0, 0xC000),
        (0.1, 0x2E66),
        (65504.0, 0x7BFF),
        (65519.99, 0x7BFF),
        (65520.0, 0x7C00),
        (1e10, 0x7C00),
        (-1e10, 0xFC00),
        (2f64.powi(-24), 0x0001),
        (2f64.powi(-25), 0x0000),
        (2f64.powi(-25) * 1.000001, 0x0001),
        (3.0 * 2f64.powi(-25), 0x0002),
        (2f64.powi(-14), 0x0400),
        (2f64.powi(-14) - 2f64.powi(-24), 0x03FF),
        (1.0 + 2f64.powi(-11), 0x3C00),
        (1.0 + 3.0 * 2f64.powi(-11), 0x3C02),
        (-0.0, 0x0000),
        (f64::NAN, 0x7E00),
        (f64::INFINITY, 0x7C00),
        (f64::NEG_INFINITY, 0xFC00),
        (1e-300, 0x0000),
    ];
    for (value, bits) in test_cases {
        assert_eq!(Float16::from_f64(*value).to_bits(), *bits, "{value}");
    }

    // an `f16` is exact as an `f32` & an `f64`
    for bits in 0..=u16::MAX {
        if let Some(value) = Float16::from_bits(bits) {
            assert_eq!(Float16::from_f64(value.to_f64()), value, "{bits:#06X}");
            assert_eq!(Float16::from_f32(f32::from(value)), value, "{bits:#06X}");
            assert_eq!(
                Float16::from_f64(value.to_shortest_f64()),
                value,
                "{bits:#06X}"
            );
        }
    }

    // the text of an `f16` is its shortest decimal
    let test_cases: &[(u16, &str)] = &[
        (0x2E66, "0.1"),
        (0x7BFF, "65500"),
        (0x3C01, "1.001"),
        (0x0001, "0.00000006"),
        (0x7E00, "NaN"),
        (0xFC00, "-inf"),
    ];
    for (bits, text) in test_cases {
        assert_eq!(half(*bits).to_string(), *text, "{bits:#06X}");
    }
}

#[test]
fn half_validation_and_order() {
    // `-0.0` & any NaN but the one NaN aren't values
    let test_cases: &[(u16, bool)] = &[
        (0x0000, true),
        (0x8000, false),
        (0x7C00, true),
        (0x7E00, true),
        (0x7E01, false),
        (0x7C01, false),
        (0xFE00, false),
        (0x8001, true),
    ];
    for (bits, is_valid) in test_cases {
        assert_eq!(Float16::is_valid_bits(*bits), *is_valid, "{bits:#06X}");
    }
    assert_eq!(Float16::from_bits_normalized(0x8000), half(0));
    assert_eq!(Float16::from_bits_normalized(0xFE01), Float16::NAN);

    // an `f16` is ordered by number, with the NaN last
    let ordered: [Float16; 7] = [
        Float16::NEG_INFINITY,
        half(0xBC00),
        half(0x8001),
        half(0x0000),
        half(0x0001),
        Float16::INFINITY,
        Float16::NAN,
    ];
    for pair in ordered.windows(2) {
        assert!(pair[0] < pair[1], "{pair:?}");
    }
}

#[test]
fn quad_conversions() {
    // an `f64` is exact as an `f128`
    let test_cases: &[(f64, u128)] = &[
        (1.0, QUAD_ONE),
        (-1.0, QUAD_ONE | 1 << 127),
        (0.5, 0x3FFE << 112),
        (-0.0, 0),
        (f64::NAN, Float128::NAN_BITS),
        (f64::INFINITY, 0x7FFF << 112),
        (f64::from_bits(1), (16383 - 1074) << 112),
        (f64::MAX, (0x43FE << 112) | ((1 << 112) - (1 << 60))),
    ];
    for (value, bits) in test_cases {
        let float: Float128 = Float128::from(*value);
        assert_eq!(float.to_bits(), *bits, "{value}");
        let back: f64 = float.to_f64();
        assert!(
            back == *value || (back.is_nan() && value.is_nan()),
            "{value}"
        );
    }

    // the nearest `f64` to an `f128`, with ties to even
    let tie: u128 = QUAD_ONE | 1 << 59;
    let test_cases: &[(u128, f64)] = &[
        (tie, 1.0),
        (tie | 1, 1.0 + f64::EPSILON),
        (tie | 1 << 60, 1.0 + 2.0 * f64::EPSILON),
        (QUAD_MAX, f64::INFINITY),
        (1, 0.0),
        ((16383 - 1075) << 112, 0.0),
        (((16383 - 1075) << 112) | 1, f64::from_bits(1)),
        ((0x43FE << 112) | ((1 << 112) - (1 << 59)), f64::INFINITY),
    ];
    for (bits, value) in test_cases {
        assert_eq!(quad(*bits).to_f64(), *value, "{bits:#034X}");
    }
}

#[test]
fn quad_text_round_trips() {
    // the text of an `f128` is its shortest decimal, laid out like an `f64` in JSON
    let test_cases: &[(u128, &str)] = &[
        (0, "0.0"),
        (QUAD_ONE, "1.0"),
        (QUAD_ONE | 1 << 127, "-1.0"),
        (0x3FFB_9999_9999_9999_9999_9999_9999_999A, "0.1"),
        (0x3FFE << 112, "0.5"),
        (Float128::NAN_BITS, "NaN"),
        (0x7FFF << 112, "Infinity"),
        (0xFFFF << 112, "-Infinity"),
    ];
    for (bits, text) in test_cases {
        assert_eq!(quad(*bits).to_string(), *text, "{bits:#034X}");
        assert_eq!(quad_text(text), quad(*bits), "{text}");
    }
    let test_cases: &[(&str, &str)] = &[
        ("1e15", "1000000000000000.0"),
        ("1e16", "1e+16"),
        ("12345.678", "12345.678"),
        ("0.00001", "0.00001"),
        ("0.000001", "1e-6"),
        ("-1.5e-300", "-1.5e-300"),
        (
            "1.189731495357231765085759326628007e4932",
            "1.189731495357231765085759326628007e+4932",
        ),
        ("6.475175119438025110924438958227647e-4966", "6e-4966"),
        ("1e5000", "Infinity"),
        ("-1e5000", "-Infinity"),
        ("1e-5000", "0.0"),
        ("-0", "0.0"),
        ("0012.50", "12.5"),
        ("3.3e-4966", "6e-4966"),
        ("3.2e-4966", "0.0"),
    ];
    for (text, expected) in test_cases {
        assert_eq!(quad_text(text).to_string(), *expected, "{text}");
    }
    assert_eq!(
        quad_text("1.189731495357231765085759326628007e4932").to_bits(),
        QUAD_MAX
    );
    assert_eq!(quad_text("6e-4966").to_bits(), 1);

    // every edge, & the `f128` of each `f64` read back from its text
    for value in quad_edges() {
        assert_eq!(quad_text(value.to_string().as_str()), value, "{value}");
    }
    for value in [
        0.1,
        1.0 / 3.0,
        2.0 / 3.0,
        1e-310,
        123456789.0,
        f64::MAX,
        f64::MIN_POSITIVE,
    ] {
        let float: Float128 = Float128::from(value);
        assert_eq!(quad_text(float.to_string().as_str()), float, "{value}");
    }

    // text that isn't a number is rejected
    for text in [
        "", "-", "1.", ".5", "1e", "1e+", "+1", " 1", "1 ", "0x1", "inf", "nan", "1,5",
    ] {
        assert_eq!(Float128::from_text(text), None, "{text:?}");
    }
}

#[test]
fn quad_validation_and_order() {
    // `-0.0` & any NaN but the one NaN aren't values
    let test_cases: &[(u128, bool)] = &[
        (0, true),
        (1 << 127, false),
        (Float128::NAN_BITS, true),
        (Float128::NAN_BITS | 1, false),
        (Float128::NAN_BITS | 1 << 127, false),
        ((0x7FFF << 112) | 1, false),
    ];
    for (bits, is_valid) in test_cases {
        assert_eq!(Float128::is_valid_bits(*bits), *is_valid, "{bits:#034X}");
    }

    // an `f128` is ordered by number, with the NaN last
    let ordered: [Float128; 6] = [
        Float128::NEG_INFINITY,
        quad(QUAD_ONE | 1 << 127),
        quad(0),
        quad(1),
        Float128::INFINITY,
        Float128::NAN,
    ];
    for pair in ordered.windows(2) {
        assert!(pair[0] < pair[1], "{pair:?}");
    }
}

#[test]
fn forms() {
    let halves: Halves = Halves::new(half(0x3C00), Float16::NAN);
    check_forms!(&halves, Halves, HalvesRef, HalvesBuf, HalvesView);
    let quads: Quads = Quads::new(quad(QUAD_MAX), Float128::NEG_INFINITY);
    check_forms!(&quads, Quads, QuadsRef, QuadsBuf, QuadsView);

    let values: [FloatFields; 2] = [
        FloatFields::new(
            Float16::default(),
            Float128::default(),
            None,
            None,
            Vec::default(),
            [Float128::default(); 2],
            BTreeSet::default(),
            BTreeMap::default(),
            Vec::default(),
            Vec::default(),
        ),
        FloatFields::new(
            half(0x2E66),
            quad_text("0.1"),
            Some(half(0x0001)),
            Some(quad(1)),
            half_edges().to_vec(),
            [Float128::NAN, quad(QUAD_MAX)],
            BTreeSet::from(half_edges()),
            quad_edges().into_iter().zip(half_edges()).collect(),
            vec![halves, Halves::new(half(0x7BFF), half(0x8001))],
            vec![quads, Quads::new(quad(1), quad(0))],
        ),
    ];
    for value in &values {
        check_forms!(
            value,
            FloatFields,
            FloatFieldsRef,
            FloatFieldsBuf,
            FloatFieldsView
        );
    }

    for edge in half_edges() {
        let message: FloatMessage = FloatMessage::default().with_one(Some(edge));
        check_forms!(
            &message,
            FloatMessage,
            FloatMessageRef,
            FloatMessageBuf,
            FloatMessageView
        );
        check_forms!(
            &FloatCase::Half(edge),
            FloatCase,
            FloatCaseRef,
            FloatCaseBuf,
            FloatCaseView
        );
    }
    for edge in quad_edges() {
        let message: FloatMessage = FloatMessage::default()
            .with_two(Some(edge))
            .with_three(Some(vec![edge, quad(QUAD_ONE)]));
        check_forms!(
            &message,
            FloatMessage,
            FloatMessageRef,
            FloatMessageBuf,
            FloatMessageView
        );
        check_forms!(
            &FloatCase::Quad(edge),
            FloatCase,
            FloatCaseRef,
            FloatCaseBuf,
            FloatCaseView
        );
    }

    // an `f16` & an `f128` are their little-endian bits
    assert_eq!(
        encode!(&FloatCase::Half(half(0x3C00))),
        join(&[&[1, 0], &[0x00, 0x3C]])
    );
    assert_eq!(
        encode!(&FloatCase::Quad(quad(QUAD_ONE))),
        join(&[&[2, 0], &QUAD_ONE.to_le_bytes()])
    );
}

#[test]
fn validation() {
    // `-0.0` & a NaN with the wrong bits are rejected wherever they are
    let is_invalid = |result: Result<(), Error>| result == Err(Error::InvalidFloat);
    let one: [u8; 2] = 0x3C00u16.to_le_bytes();
    for bits in [0x8000u16, 0x7E01, 0xFE00] {
        let bad: [u8; 2] = bits.to_le_bytes();
        assert!(
            is_invalid(HalvesRef::validate(&join(&[&one, &bad]))),
            "{bits:#06X}"
        );
        assert!(
            is_invalid(ListRef::<Float16>::validate(&bad)),
            "{bits:#06X}"
        );
        assert!(
            is_invalid(ListRef::<Halves>::validate(&join(&[
                &one, &one, &one, &bad
            ]))),
            "{bits:#06X}"
        );
        assert!(
            is_invalid(FloatCaseRef::validate(&join(&[&[1, 0], &bad]))),
            "{bits:#06X}"
        );
    }
    let quad_one: [u8; 16] = QUAD_ONE.to_le_bytes();
    for bits in [1u128 << 127, Float128::NAN_BITS | 1] {
        let bad: [u8; 16] = bits.to_le_bytes();
        assert!(
            is_invalid(QuadsRef::validate(&join(&[&quad_one, &bad]))),
            "{bits:#034X}"
        );
        assert!(
            is_invalid(ListRef::<Float128>::validate(&bad)),
            "{bits:#034X}"
        );
        assert!(
            is_invalid(ListRef::<Quads>::validate(&join(&[&bad, &quad_one]))),
            "{bits:#034X}"
        );
        assert!(
            is_invalid(FloatCaseRef::validate(&join(&[&[2, 0], &bad]))),
            "{bits:#034X}"
        );
    }

    // the fields of a struct & of a message
    let value: FloatFields = FloatFields::new(
        half(0x3C00),
        quad(QUAD_ONE),
        Some(half(0x3C00)),
        None,
        Vec::default(),
        [quad(QUAD_ONE); 2],
        BTreeSet::default(),
        BTreeMap::default(),
        Vec::default(),
        Vec::default(),
    );
    let bytes: Vec<u8> = encode!(&value);
    for (offset, size) in [(0, 2), (2, 16), (18, 2), (36, 16)] {
        let mut invalid: Vec<u8> = bytes.clone();
        invalid[offset + size - 1] = 0x80;
        invalid[offset..offset + size - 1].fill(0);
        assert!(
            is_invalid(FloatFieldsRef::validate(&invalid)),
            "offset: {offset}"
        );
    }
    let mut message: Vec<u8> = encode!(&FloatMessage::default().with_two(Some(quad(QUAD_ONE))));
    let start: usize = message.len() - 16;
    message[start..].copy_from_slice(&(1u128 << 127).to_le_bytes());
    assert!(is_invalid(FloatMessageRef::validate(&message)));
}

#[test]
fn serde() {
    // an `f16` is the number of its shortest decimal, & an `f128` is the text of it
    let message: FloatMessage = FloatMessage::default()
        .with_one(Some(half(0x2E66)))
        .with_two(Some(quad_text("0.1")))
        .with_three(Some(vec![
            Float128::NAN,
            Float128::NEG_INFINITY,
            quad(QUAD_MAX),
        ]));
    assert_eq!(
        check_serde(&message),
        r#"{"one":0.1,"two":"0.1","three":["NaN","-Infinity","1.189731495357231765085759326628007e+4932"]}"#
    );
    let test_cases: &[(Float16, &str)] = &[
        (half(0x7BFF), "65500.0"),
        (half(0x0001), "6e-8"),
        (Float16::NAN, r#""NaN""#),
        (Float16::NEG_INFINITY, r#""-Infinity""#),
    ];
    for (value, json) in test_cases {
        assert_eq!(check_serde(value), *json, "{value:?}");
    }

    // a number is read as the nearest `f16`, & one past the largest is rejected
    assert_eq!(from_json::<Float16>("0.1000001").unwrap(), half(0x2E66));
    assert_eq!(from_json::<Float16>("65519").unwrap(), half(0x7BFF));
    assert!(from_json::<Float16>("65520").is_err());
    assert!(from_json::<Float16>("1e300").is_err());

    // an `f128` is never a number, which would lose its precision
    assert!(from_json::<Float128>("0.1").is_err());
    assert!(from_json::<Float128>(r#""0.1x""#).is_err());

    // a map of `f128` keys is a list of entries, since a float isn't a text key
    let value: FloatFields = FloatFields::new(
        half(0),
        quad(0),
        None,
        None,
        Vec::default(),
        [quad(0); 2],
        BTreeSet::from([half(0x3C00)]),
        BTreeMap::from([(quad(QUAD_ONE), half(0x3C00))]),
        Vec::default(),
        Vec::default(),
    );
    assert!(check_serde(&value).contains(r#""eight":[["1.0",1.0]]"#));

    // in a binary format both are their bits, & `-0.0` & any NaN are normalized
    let bytes: Vec<u8> = postcard::to_stdvec(&0x8000u16).unwrap();
    assert_eq!(postcard::from_bytes::<Float16>(&bytes), Ok(half(0)));
    let bytes: Vec<u8> = postcard::to_stdvec(&(Float128::NAN_BITS | 1)).unwrap();
    assert_eq!(postcard::from_bytes::<Float128>(&bytes), Ok(Float128::NAN));
}
