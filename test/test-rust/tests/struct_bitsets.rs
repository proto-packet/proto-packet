#[macro_use]
mod support;

use proto_packet::DecodeError;
use proto_packet::build::{List, Map};
use proto_packet::io::{Element, EncodedBitset};
use proto_packet::types::Bitset;
use proto_packet_test::structs::bitsets::{
    BitSetFields, BitSetFieldsBuf, BitSetFieldsBuilder, BitSetFieldsRef, BitSetFieldsView,
    BitSetMessage, BitSetMessageBuf, BitSetMessageRef, BitSetMessageView, BitSetVariant,
    BitSetVariantBuf, BitSetVariantRef, BitSetVariantView,
};
use std::collections::BTreeMap;

/// Creates the bitset of the `bits`.
fn bits(bits: &[bool]) -> Bitset {
    Bitset::from(bits)
}

/// Encodes the `bitset`.
fn encode(bitset: &Bitset) -> Vec<u8> {
    let mut bytes: Vec<u8> = vec![0; bitset.element_len().unwrap()];
    unsafe { bitset.encode_element_unchecked(bytes.as_mut_slice()) };
    bytes
}

#[test]
fn bitsets() {
    // a bitset is like a list of `bool` values, stored 8 to a byte
    let mut bitset: Bitset = Bitset::new();
    for index in 0..10 {
        bitset.push(index % 3 == 0);
    }
    assert_eq!(bitset.len(), 10);
    assert_eq!(bitset.get(3), Some(true));
    assert_eq!(bitset.get(10), None);
    assert_eq!(bitset.set(4, true), Some(false));
    assert_eq!(bitset.set(10, true), None);
    assert_eq!(bitset.bits(), [0b0101_1001, 0b10]);
    assert_eq!(
        bitset.iter().collect::<Vec<bool>>(),
        [
            true, false, false, true, true, false, true, false, false, true
        ]
    );
    assert_eq!(format!("{:?}", bits(&[true, false])), "[true, false]");

    // a bitset is ordered by its first bit that differs, & then by its length
    let test_cases: [(&[bool], &[bool]); 3] = [
        (&[], &[false]),
        (&[false, true], &[true]),
        (&[true, false], &[true, false, false]),
    ];
    for (a, b) in test_cases {
        assert!(bits(a) < bits(b), "a: {a:?}, b: {b:?}");
        assert!(
            bits(a).as_encoded() < bits(b).as_encoded(),
            "a: {a:?}, b: {b:?}"
        );
    }
}

#[test]
fn encoding() {
    // a bitset is its count of unused bits, then its bits, & no bits are no bytes
    let test_cases: [(&[bool], &[u8]); 5] = [
        (&[], &[]),
        (&[true], &[7, 0b1]),
        (&[true; 8], &[0, 0xFF]),
        (&[true, false, true], &[5, 0b101]),
        (&[true; 9], &[7, 0xFF, 0b1]),
    ];
    for (value, expected) in test_cases {
        assert_eq!(encode(&bits(value)), expected, "{value:?}");
        let encoded: EncodedBitset<'_> = EncodedBitset::new(expected).unwrap();
        assert_eq!(encoded.decode(), bits(value), "{value:?}");
    }

    // the count of unused bits is at most 7, there are bits after it, & the unused bits are 0
    let invalid: [&[u8]; 3] = [&[8, 0], &[0], &[7, 0b10]];
    for bytes in invalid {
        assert_eq!(
            EncodedBitset::validate(bytes),
            Err(DecodeError::InvalidBitPadding),
            "{bytes:?}"
        );
    }
}

#[test]
fn forms() {
    let values: [BitSetFields; 2] = [
        BitSetFields::new(Bitset::new(), None, Vec::default(), BTreeMap::default()),
        BitSetFields::new(
            bits(&[true, false, true]),
            Some(bits(&[false; 9])),
            vec![bits(&[true]), Bitset::new()],
            BTreeMap::from([
                (bits(&[true]), bits(&[false])),
                (Bitset::new(), bits(&[true])),
            ]),
        ),
    ];
    for value in &values {
        check_forms!(
            value,
            BitSetFields,
            BitSetFieldsRef,
            BitSetFieldsBuf,
            BitSetFieldsView
        );
    }

    let message: BitSetMessage = BitSetMessage::default().with_one(Some(bits(&[true; 3])));
    check_forms!(
        &message,
        BitSetMessage,
        BitSetMessageRef,
        BitSetMessageBuf,
        BitSetMessageView
    );
    let variant: BitSetVariant = BitSetVariant::Bits(bits(&[false, true]));
    check_forms!(
        &variant,
        BitSetVariant,
        BitSetVariantRef,
        BitSetVariantBuf,
        BitSetVariantView
    );
}

#[test]
fn builders() {
    // a builder borrows its bitsets
    let one: Bitset = bits(&[true, false, true]);
    let three: [&Bitset; 2] = [&one, &one];
    let four: [(Bitset, &Bitset); 1] = [(Bitset::new(), &one)];
    let builder: BitSetFieldsBuilder<'_> = BitSetFieldsBuilder {
        one: &one,
        two: Some(&one),
        three: List::from(&three),
        four: Map::from(&four),
    };
    let native: BitSetFields = BitSetFields::new(
        one.clone(),
        Some(one.clone()),
        vec![one.clone(), one.clone()],
        BTreeMap::from([(Bitset::new(), one.clone())]),
    );
    assert_eq!(encode!(&builder), encode!(&native));
}
