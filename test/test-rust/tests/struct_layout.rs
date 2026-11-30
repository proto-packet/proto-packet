#[macro_use]
mod support;

use proto_packet::DecodeError;
use proto_packet::io::Element;
use proto_packet_test::structs::empty::Empty;
use proto_packet_test::structs::layout::{
    FlagHolder, FlagHolderBuf, FlagHolderRef, FlagHolderView, Flags, FlagsBuf, FlagsRef, FlagsView,
    ManyBits, ManyBitsBuf, ManyBitsRef, ManyBitsView, OddArrays, OddArraysBuf, OddArraysRef,
    OddArraysView, TextHolder, TextHolderBuf, TextHolderRef, TextHolderView, Texts, TextsBuf,
    TextsRef, TextsView,
};
use support::{join, le32};

/// Creates a `ManyBits` with the bits of the first byte, `nine` & `ten`.
fn many_bits(first: u8, nine: bool, ten: Option<bool>) -> ManyBits {
    let bit = |index: u8| -> bool { first & (1 << index) != 0 };
    ManyBits::new(
        bit(0),
        bit(1),
        bit(2),
        bit(3),
        bit(4),
        bit(5),
        bit(6),
        bit(7),
        nine,
        ten,
    )
}

/// Creates the `Texts` with the texts.
fn texts(one: &str, two: &str, three: &str) -> Texts {
    Texts::new(one.to_string(), two.to_string(), three.to_string())
}

#[test]
fn many_bits_bytes() {
    // bit 8 is bit 0 of the second byte, & `ten` is its presence bit & then its value bit
    let test_cases: &[(ManyBits, [u8; 2])] = &[
        (many_bits(0, false, None), [0x00, 0x00]),
        (many_bits(0x01, true, Some(true)), [0x01, 0b111]),
        (many_bits(0x80, false, Some(false)), [0x80, 0b010]),
        (many_bits(0xFF, true, None), [0xFF, 0b001]),
    ];
    for (value, expected) in test_cases {
        let bytes: Vec<u8> = check_forms!(value, ManyBits, ManyBitsRef, ManyBitsBuf, ManyBitsView);
        assert_eq!(bytes, expected, "{value:?}");
    }
    assert_eq!(<ManyBits as Element>::SIZE, Some(2));
}

#[test]
fn many_bits_rejects() {
    // each unused bit of the second byte
    for bit in 3..8 {
        let bytes: [u8; 2] = [0x00, 1 << bit];
        assert_eq!(
            ManyBitsRef::validate(&bytes),
            Err(DecodeError::InvalidBitPadding),
            "bit: {bit}"
        );
    }

    // the value bit of `ten` when it is absent
    assert_eq!(
        ManyBitsRef::validate(&[0x00, 0b100]),
        Err(DecodeError::InvalidOptional)
    );
}

#[test]
fn flags_bytes() {
    // a fixed-size struct with a presence bit is still fixed-size: [count][bits: set, count]
    let test_cases: &[(Flags, [u8; 2])] = &[
        (Flags::new(false, None), [0x00, 0x00]),
        (Flags::new(true, None), [0x00, 0x01]),
        (Flags::new(false, Some(7)), [0x07, 0x02]),
        (Flags::new(true, Some(u8::MAX)), [0xFF, 0x03]),
    ];
    for (value, expected) in test_cases {
        let bytes: Vec<u8> = check_forms!(value, Flags, FlagsRef, FlagsBuf, FlagsView);
        assert_eq!(bytes, expected, "{value:?}");
    }
    assert_eq!(<Flags as Element>::SIZE, Some(2));

    // a struct in the header holds its own bits: [first][flags: count, bits][bits: last]
    let test_cases: &[(FlagHolder, [u8; 4])] = &[
        (
            FlagHolder::new(0, Flags::new(false, None), false),
            [0, 0, 0, 0],
        ),
        (
            FlagHolder::new(1, Flags::new(true, Some(7)), true),
            [1, 7, 0x03, 0x01],
        ),
        (
            FlagHolder::new(u8::MAX, Flags::new(false, Some(0)), true),
            [0xFF, 0, 0x02, 0x01],
        ),
    ];
    for (value, expected) in test_cases {
        let bytes: Vec<u8> = check_forms!(
            value,
            FlagHolder,
            FlagHolderRef,
            FlagHolderBuf,
            FlagHolderView
        );
        assert_eq!(bytes, expected, "{value:?}");
    }
    assert_eq!(<FlagHolder as Element>::SIZE, Some(4));
}

#[test]
fn flags_rejects() {
    // an unused bit of the inner struct, & then of the outer one
    assert_eq!(
        FlagHolderRef::validate(&[1, 7, 0x07, 0x01]),
        Err(DecodeError::InvalidBitPadding)
    );
    assert_eq!(
        FlagHolderRef::validate(&[1, 7, 0x03, 0x03]),
        Err(DecodeError::InvalidBitPadding)
    );

    // the absent `count` of the inner struct isn't 0
    assert_eq!(
        FlagHolderRef::validate(&[1, 7, 0x01, 0x01]),
        Err(DecodeError::InvalidOptional)
    );
}

#[test]
fn texts_bytes() {
    // [ends: 2][one][two][three], the ends from the start of the end list, which is the start
    // of the struct
    let value: Texts = texts("a", "bc", "");
    let bytes: Vec<u8> = check_forms!(&value, Texts, TextsRef, TextsBuf, TextsView);
    assert_eq!(bytes, join(&[&le32(9), &le32(11), b"a", b"bc"]));

    // a struct in the tail counts its ends from its own end list, & the end of the outer struct
    // counts from the outer end list at 1
    // [id][end][texts: ends, one, two, three][note]
    let value: TextHolder = TextHolder::new(5, texts("a", "bc", ""), "z".to_string());
    let bytes: Vec<u8> = check_forms!(
        &value,
        TextHolder,
        TextHolderRef,
        TextHolderBuf,
        TextHolderView
    );
    assert_eq!(
        bytes,
        join(&[&[5], &le32(15), &le32(9), &le32(11), b"a", b"bc", b"z"])
    );
}

#[test]
fn texts_rejects() {
    // the ends go down
    let bytes: Vec<u8> = join(&[&le32(11), &le32(9), b"a", b"bc"]);
    assert_eq!(TextsRef::validate(&bytes), Err(DecodeError::InvalidEnd));

    // the ends of the inner struct go down
    let bytes: Vec<u8> = join(&[&[5], &le32(15), &le32(11), &le32(9), b"a", b"bc", b"z"]);
    assert_eq!(
        TextHolderRef::validate(&bytes),
        Err(DecodeError::InvalidEnd)
    );

    // an end of the inner struct counted from the start of the outer struct
    let bytes: Vec<u8> = join(&[&[5], &le32(15), &le32(14), &le32(16), b"a", b"bc", b"z"]);
    assert!(TextHolderRef::validate(&bytes).is_err());
}

#[test]
fn odd_arrays_bytes() {
    // [flags: a byte for each inner array][empties: no bytes][bits: last]
    let test_cases: &[(OddArrays, [u8; 3])] = &[
        (
            OddArrays::new([[false; 3]; 2], [Empty::new(); 2], false),
            [0x00, 0x00, 0x00],
        ),
        (
            OddArrays::new(
                [[true, false, true], [false, true, true]],
                [Empty::new(); 2],
                true,
            ),
            [0b101, 0b110, 0x01],
        ),
    ];
    for (value, expected) in test_cases {
        let bytes: Vec<u8> =
            check_forms!(value, OddArrays, OddArraysRef, OddArraysBuf, OddArraysView);
        assert_eq!(bytes, expected, "{value:?}");
    }
    assert_eq!(<OddArrays as Element>::SIZE, Some(3));

    // a bit after the last element of an inner array
    assert_eq!(
        OddArraysRef::validate(&[0b1101, 0b110, 0x01]),
        Err(DecodeError::InvalidBitPadding)
    );
}
