#[macro_use]
mod support;

use proto_packet::types::{Probability8, Probability16, Probability32};
use proto_packet_test::numbers::probabilities::{
    Odds, OddsBuf, OddsRef, OddsView, ProbabilityCase, ProbabilityCaseBuf, ProbabilityCaseRef,
    ProbabilityCaseView, ProbabilityFields, ProbabilityFieldsBuf, ProbabilityFieldsRef,
    ProbabilityFieldsView, ProbabilityMessage, ProbabilityMessageBuf, ProbabilityMessageRef,
    ProbabilityMessageView,
};
use std::collections::BTreeMap;
use support::{check_serde, from_json, join};

#[test]
fn probabilities() {
    // a probability is `n / MAX`, so 0 and 1 are exact
    assert_eq!(Probability8::ZERO.to_f64(), 0.0);
    assert_eq!(Probability8::ONE.to_f64(), 1.0);
    assert_eq!(Probability32::ONE.to_bits(), u32::MAX);
    assert_eq!(Probability8::from_bits(51).to_f64(), 0.2);
    assert_eq!(Probability16::from_bits(32768).to_f64(), 32768.0 / 65535.0);

    // the nearest probability, clamped to 0 and 1
    let test_cases: &[(f64, u8)] = &[
        (0.0, 0),
        (1.0, 255),
        (0.5, 128),
        (0.2, 51),
        (0.001, 0),
        (0.002, 1),
        (-0.5, 0),
        (1.5, 255),
        (f64::NAN, 0),
        (f64::INFINITY, 255),
        (f64::NEG_INFINITY, 0),
    ];
    for (value, bits) in test_cases {
        assert_eq!(Probability8::from_f64(*value).to_bits(), *bits, "{value}");
    }

    // every probability is read back from its `f64`
    for bits in 0..=u16::MAX {
        let value: Probability16 = Probability16::from_bits(bits);
        assert_eq!(Probability16::from_f64(value.to_f64()), value, "{bits}");
    }
    for bits in [
        0,
        1,
        2,
        u32::MAX / 2,
        u32::MAX / 2 + 1,
        u32::MAX - 1,
        u32::MAX,
    ] {
        let value: Probability32 = Probability32::from_bits(bits);
        assert_eq!(Probability32::from_f64(value.to_f64()), value, "{bits}");
    }

    // it is ordered by its bits
    assert!(Probability8::from_bits(1) < Probability8::from_bits(2));
}

#[test]
fn forms() {
    let odds: Odds = Odds::new(Probability16::ONE, Probability16::ZERO);
    check_forms!(&odds, Odds, OddsRef, OddsBuf, OddsView);
    let values: [ProbabilityFields; 2] = [
        ProbabilityFields::new(
            Probability8::ZERO,
            Probability16::ZERO,
            Probability32::ZERO,
            None,
            Vec::default(),
            [Probability16::ZERO; 3],
            BTreeMap::default(),
            Vec::default(),
        ),
        ProbabilityFields::new(
            Probability8::ONE,
            Probability16::from_bits(32768),
            Probability32::from_bits(u32::MAX / 2),
            Some(Probability8::from_bits(128)),
            vec![Probability32::ZERO, Probability32::ONE],
            [
                Probability16::ZERO,
                Probability16::from_bits(1),
                Probability16::ONE,
            ],
            BTreeMap::from([
                (Probability8::ZERO, Probability32::ONE),
                (Probability8::ONE, Probability32::ZERO),
            ]),
            vec![
                odds,
                Odds::new(
                    Probability16::from_bits(16384),
                    Probability16::from_bits(49151),
                ),
            ],
        ),
    ];
    for value in &values {
        check_forms!(
            value,
            ProbabilityFields,
            ProbabilityFieldsRef,
            ProbabilityFieldsBuf,
            ProbabilityFieldsView
        );
    }
    for bits in [0, 128, 255] {
        let message: ProbabilityMessage = ProbabilityMessage::default()
            .with_one(Some(Probability8::from_bits(bits)))
            .with_two(Some(Probability32::from_bits(u32::from(bits) << 24)));
        check_forms!(
            &message,
            ProbabilityMessage,
            ProbabilityMessageRef,
            ProbabilityMessageBuf,
            ProbabilityMessageView
        );
    }
    for case in [
        ProbabilityCase::Eight(Probability8::from_bits(128)),
        ProbabilityCase::ThirtyTwo(Probability32::ONE),
    ] {
        check_forms!(
            &case,
            ProbabilityCase,
            ProbabilityCaseRef,
            ProbabilityCaseBuf,
            ProbabilityCaseView
        );
    }

    // a probability is its little-endian bits, and every bit pattern is a probability
    assert_eq!(
        encode!(&ProbabilityCase::ThirtyTwo(Probability32::from_bits(
            0x0102_0304
        ))),
        join(&[&[2, 0], &[4, 3, 2, 1]])
    );
}

#[test]
fn serde() {
    // a probability is its number, which is read back as the same probability
    let message: ProbabilityMessage = ProbabilityMessage::default()
        .with_one(Some(Probability8::from_bits(51)))
        .with_two(Some(Probability32::ONE));
    assert_eq!(check_serde(&message), r#"{"one":0.2,"two":1.0}"#);
    let value: Probability32 = Probability32::from_bits(u32::MAX / 3);
    assert_eq!(check_serde(&value), "0.3333333333333333");

    // a number from 0 to 1 is read as the nearest probability
    assert_eq!(from_json::<Probability8>("1").unwrap(), Probability8::ONE);
    assert_eq!(
        from_json::<Probability8>("0.5").unwrap(),
        Probability8::from_bits(128)
    );
    for json in ["-0.1", "1.01", "2", "-1", r#""0.5""#] {
        assert!(from_json::<Probability8>(json).is_err(), "json: {json}");
    }

    // in a binary format a probability is its bits
    let bytes: Vec<u8> = postcard::to_stdvec(&51u8).unwrap();
    assert_eq!(
        postcard::to_stdvec(&Probability8::from_bits(51)).unwrap(),
        bytes
    );
    assert_eq!(
        postcard::from_bytes::<Probability8>(&bytes),
        Ok(Probability8::from_bits(51))
    );
}
