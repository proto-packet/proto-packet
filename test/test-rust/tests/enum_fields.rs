#[macro_use]
mod support;

use proto_packet::io::EncodedArray;
use proto_packet::io::EncodedList;
use proto_packet::io::EncodedMap;
use proto_packet_test::enums::colors::{Color, ColorTwo, Level};
use proto_packet_test::enums::fields::{
    EnumCollections, EnumCollectionsBuf, EnumCollectionsRef, EnumCollectionsView, EnumFields,
    EnumFieldsBuf, EnumFieldsMut, EnumFieldsRef, EnumFieldsView, EnumFieldsViewMut, EnumMessage,
    EnumMessageBuf, EnumMessageRef, EnumMessageView,
};
use std::collections::BTreeMap;
use std::num::NonZeroU16;
use support::{join, le16, le32};

/// Gets the color with the `tag_number`, which can be one it has no case for.
fn color(tag_number: u16) -> Color {
    Color::from_tag_number(NonZeroU16::new(tag_number).unwrap())
}

/// The `EnumCollections` with every field present.
fn collections() -> EnumCollections {
    EnumCollections::new(
        vec![Color::Red, Color::Blue],
        [Color::Red, Color::Green, Color::Blue],
        BTreeMap::from([(Level::High, Color::Green), (Level::Low, Color::Red)]),
        Some([Level::Max, Level::Low]),
    )
}

#[test]
fn forms() {
    let values: Vec<EnumFields> = vec![
        EnumFields::new(Color::Red, None, 0, Level::Low),
        EnumFields::new(Color::Green, Some(Color::Blue), 9, Level::High),
        EnumFields::new(color(4), Some(color(u16::MAX)), u8::MAX, Level::Max),
    ];
    for value in values {
        check_forms!(
            &value,
            EnumFields,
            EnumFieldsRef,
            EnumFieldsBuf,
            EnumFieldsView
        );
    }

    let values: Vec<EnumCollections> = vec![
        EnumCollections::new(Vec::default(), [Color::Red; 3], BTreeMap::default(), None),
        collections(),
        collections().with_one(vec![color(9); 5]),
    ];
    for value in values {
        check_forms!(
            &value,
            EnumCollections,
            EnumCollectionsRef,
            EnumCollectionsBuf,
            EnumCollectionsView
        );
    }

    let values: Vec<EnumMessage> = vec![
        EnumMessage::default(),
        EnumMessage::default().with_one(Some(Color::Blue)),
        EnumMessage::default()
            .with_one(Some(color(4)))
            .with_two(Some(vec![Color::Green, Color::Red]))
            .with_three(Some(BTreeMap::from([
                (Color::Blue, Level::Low),
                (Color::Red, Level::Max),
            ]))),
    ];
    for value in values {
        check_forms!(
            &value,
            EnumMessage,
            EnumMessageRef,
            EnumMessageBuf,
            EnumMessageView
        );
    }
}

#[test]
fn bytes() {
    // [one: u16][two: u16][three: u8][four: u16], with no bits
    let test_cases: Vec<(EnumFields, Vec<u8>)> = vec![
        (
            EnumFields::new(Color::Green, Some(Color::Blue), 9, Level::High),
            join(&[&le16(2), &le16(3), &[9], &le16(300)]),
        ),
        // an absent enum is 0, with no presence bit
        (
            EnumFields::new(Color::Red, None, 9, Level::Max),
            join(&[&le16(1), &le16(0), &[9], &le16(u16::MAX)]),
        ),
        // a tag number without a case is written back
        (
            EnumFields::new(color(1000), Some(color(4)), 9, Level::Low),
            join(&[&le16(1000), &le16(4), &[9], &le16(1)]),
        ),
    ];
    for (value, expected) in test_cases {
        assert_eq!(encode!(&value), expected, "{value:?}");
    }

    // [two: 3 enums][four: 2 enums][bits: four][ends: 1][one][three]
    // the end list is at 11 & ends the header at 15, & `one` is 4 bytes, so it ends 8 after
    // the start of the end list
    // the keys of the map are in the order of their tag numbers
    assert_eq!(
        encode!(&collections()),
        join(&[
            &le16(1),
            &le16(2),
            &le16(3),
            &le16(u16::MAX),
            &le16(1),
            &[0b1],
            &le32(8),
            &le16(1),
            &le16(3),
            &le32(8),
            &le16(1),
            &le16(300),
            &le16(1),
            &le16(2),
        ])
    );

    // an enum is 2 bytes in a message
    assert_eq!(
        encode!(&EnumMessage::default().with_one(Some(Color::Blue))),
        join(&[&le16(1), &le16(1), &le16(3)])
    );
}

#[test]
fn validation() {
    let test_cases: Vec<(Vec<u8>, bool)> = vec![
        (join(&[&le16(2), &le16(3), &[9], &le16(300)]), true),
        // an enum is never 0
        (join(&[&le16(0), &le16(3), &[9], &le16(300)]), false),
        (join(&[&le16(2), &le16(3), &[9], &le16(0)]), false),
        // an optional enum is absent when it is 0
        (join(&[&le16(2), &le16(0), &[9], &le16(300)]), true),
        // a tag number without a case
        (join(&[&le16(77), &le16(88), &[9], &le16(99)]), true),
        // the struct is exactly its size
        (join(&[&le16(2), &le16(3), &[9], &[1]]), false),
        (join(&[&le16(2), &le16(3), &[9], &le16(300), &[0]]), false),
    ];
    for (bytes, is_valid) in test_cases {
        assert_eq!(
            EnumFieldsRef::new(bytes.as_slice()).is_ok(),
            is_valid,
            "bytes: {bytes:?}"
        );
    }

    // a list of enums
    let test_cases: &[(&[u8], bool)] = &[
        (&[], true),
        (&[1, 0], true),
        (&[1, 0, 9, 9], true),
        (&[1, 0, 0, 0], false),
        (&[1, 0, 2], false),
    ];
    for (bytes, is_valid) in test_cases {
        assert_eq!(
            EncodedList::<Color>::new(bytes).is_ok(),
            *is_valid,
            "bytes: {bytes:?}"
        );
    }

    // the keys of a map are strictly increasing by their tag numbers
    // [keys end][keys: 2 enums][values: 2 bytes]
    let test_cases: &[(u16, u16, bool)] = &[
        (1, 300, true),
        (300, 1, false),
        (1, 1, false),
        (0, 1, false),
        (255, 256, true),
    ];
    for (first, second, is_valid) in test_cases {
        let bytes: Vec<u8> = join(&[&le32(8), &le16(*first), &le16(*second), &[0, 0]]);
        assert_eq!(
            EncodedMap::<Level, u8>::new(bytes.as_slice()).is_ok(),
            *is_valid,
            "keys: {first} {second}"
        );
    }

    // an enum of a message is 2 bytes that aren't 0
    let test_cases: Vec<(Vec<u8>, bool)> = vec![
        (join(&[&le16(1), &le16(1), &le16(3)]), true),
        (join(&[&le16(1), &le16(1), &le16(4)]), true),
        (join(&[&le16(1), &le16(1), &le16(0)]), false),
        (join(&[&le16(1), &le16(1), &[3]]), false),
        (join(&[&le16(1), &le16(1), &[3, 0, 0]]), false),
    ];
    for (bytes, is_valid) in test_cases {
        assert_eq!(
            EnumMessageRef::new(bytes.as_slice()).is_ok(),
            is_valid,
            "bytes: {bytes:?}"
        );
    }
}

#[test]
fn getters() {
    let value: EnumFields = EnumFields::new(Color::Green, Some(Color::Blue), 9, Level::High);
    let bytes: Vec<u8> = encode!(&value);
    let encoded: EnumFieldsRef<'_> = EnumFieldsRef::new(bytes.as_slice()).unwrap();
    for view in [EnumFieldsView::from(&value), EnumFieldsView::from(encoded)] {
        assert_eq!(view.one(), Color::Green, "{view:?}");
        assert_eq!(view.two(), Some(Color::Blue), "{view:?}");
        assert_eq!(view.three(), 9, "{view:?}");
        assert_eq!(view.four(), Level::High, "{view:?}");
    }
    assert_eq!(encoded.one(), Color::Green);
    assert_eq!(encoded.two(), Some(Color::Blue));
    assert_eq!(value.four(), Level::High);

    let bytes: Vec<u8> = join(&[&le16(4), &le16(0), &[9], &le16(2)]);
    let encoded: EnumFieldsRef<'_> = EnumFieldsRef::new(bytes.as_slice()).unwrap();
    assert_eq!(encoded.one(), color(4));
    assert_eq!(encoded.two(), None);
    assert_eq!(encoded.four().tag_number().get(), 2);

    // a later version of the enum reads the case
    assert_eq!(
        ColorTwo::from_tag_number_optional(u32::from(encoded.one().tag_number().get())),
        Some(ColorTwo::Alpha)
    );
    // a tag number without a case is written back unchanged
    assert_eq!(
        encode!(&EnumFields::decode_from_slice(bytes.as_slice()).unwrap()),
        bytes
    );

    let value: EnumCollections = collections();
    let bytes: Vec<u8> = encode!(&value);
    let encoded: EnumCollectionsRef<'_> = EnumCollectionsRef::new(bytes.as_slice()).unwrap();
    assert_eq!(encoded.one().get(1), Some(Color::Blue));
    assert_eq!(encoded.two().get(2), Some(Color::Blue));
    assert_eq!(encoded.three().get(&Level::High), Some(Color::Green));
    assert_eq!(encoded.three().get(&Level::Max), None);
    assert_eq!(encoded.four().unwrap().decode(), [Level::Max, Level::Low]);

    let value: EnumMessage = EnumMessage::default()
        .with_one(Some(Color::Blue))
        .with_two(Some(vec![Color::Green]));
    let bytes: Vec<u8> = encode!(&value);
    let encoded: EnumMessageRef<'_> = EnumMessageRef::new(bytes.as_slice()).unwrap();
    assert_eq!(value.one(), Some(Color::Blue));
    assert_eq!(encoded.one(), Some(Color::Blue));
    assert_eq!(encoded.two().unwrap().get(0), Some(Color::Green));
    assert!(encoded.three().is_none());
}

#[test]
fn setters() {
    let expected: EnumFields = EnumFields::new(Color::Blue, None, 9, Level::Max);
    let start: EnumFields = EnumFields::new(Color::Red, Some(Color::Green), 9, Level::Low);

    let mut native: EnumFields = start;
    let mut buf: EnumFieldsBuf = EnumFieldsBuf::from(&start);
    let views: [EnumFieldsViewMut<'_>; 2] = [
        EnumFieldsViewMut::from(&mut native),
        EnumFieldsViewMut::from(&mut buf),
    ];
    for mut view in views {
        view.set_one(Color::Blue);
        view.set_two(None);
        view.set_four(Level::Max);
    }
    assert_eq!(native, expected);
    assert_eq!(buf, expected);

    let mut bytes: Vec<u8> = encode!(&start);
    let mut fields: EnumFieldsMut<'_> = EnumFieldsMut::new(bytes.as_mut_slice()).unwrap();
    fields.set_one(Color::Blue);
    fields.set_two(None);
    fields.set_four(Level::Max);
    assert_eq!(bytes, encode!(&expected));

    let mut fields: EnumFieldsMut<'_> = EnumFieldsMut::new(bytes.as_mut_slice()).unwrap();
    fields.set_two(Some(color(4)));
    assert_eq!(bytes, encode!(&expected.with_two(Some(color(4)))));

    let mut buf: EnumMessageBuf = EnumMessageBuf::try_from(&EnumMessage::default()).unwrap();
    buf.set_two(Some(&[Color::Green, Color::Red])).unwrap();
    buf.set_one(Some(Color::Blue)).unwrap();
    buf.set_one(Some(Color::Red)).unwrap();
    let expected: EnumMessage = EnumMessage::default()
        .with_one(Some(Color::Red))
        .with_two(Some(vec![Color::Green, Color::Red]));
    assert_eq!(buf.as_bytes(), encode!(&expected));
    assert_eq!(buf.decode(), expected);
}

#[test]
fn zero_in_collections() {
    // an enum is never 0, in an array or as the value of a map
    assert!(EncodedArray::<Color, 3>::new(&join(&[&le16(1), &le16(2), &le16(1)])).is_ok());
    assert!(EncodedArray::<Color, 3>::new(&join(&[&le16(1), &le16(0), &le16(1)])).is_err());
    assert!(EncodedMap::<Level, Color>::new(&join(&[&le32(6), &le16(1), &le16(2)])).is_ok());
    assert!(EncodedMap::<Level, Color>::new(&join(&[&le32(6), &le16(1), &le16(0)])).is_err());
}
