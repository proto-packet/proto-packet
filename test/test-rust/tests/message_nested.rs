#[macro_use]
mod support;

use proto_packet_test::messages::nested::{
    Label, LabelBuf, LabelRef, LabelView, MessageFields, MessageFieldsBuf, MessageFieldsRef,
    MessageFieldsView, NamedFields, NamedFieldsBuf, NamedFieldsRef, NamedFieldsView,
};
use proto_packet_test::structs::empty::Empty;
use proto_packet_test::structs::nested::Point;
use proto_packet_test::structs::types::SpecialTypes;
use support::{UUID_BYTES, bits, join, le16, le32, uuid};

/// Creates a `Label` with the `text`.
fn label(text: &str) -> Label {
    Label::default().with_text(Some(text.to_string()))
}

/// The `NamedFields` with every field present.
fn present() -> NamedFields {
    NamedFields::default()
        .with_one(Some(Point::new(1, 2)))
        .with_two(Some(SpecialTypes::new(uuid(), "ab".to_string())))
        .with_three(Some(label("a")))
        .with_four(Some(Empty::new()))
        .with_five(Some(Box::new(
            NamedFields::default().with_three(Some(Label::default())),
        )))
}

#[test]
fn forms() {
    let values: Vec<Label> = vec![
        Label::default(),
        label(""),
        label("a"),
        label("longer text"),
    ];
    for value in values {
        check_forms!(&value, Label, LabelRef, LabelBuf, LabelView);
    }

    let values: Vec<NamedFields> = vec![
        NamedFields::default(),
        present(),
        NamedFields::default().with_four(Some(Empty::new())),
        NamedFields::default().with_five(Some(Box::new(NamedFields::default()))),
        NamedFields::default().with_five(Some(Box::new(
            present().with_five(Some(Box::new(present()))),
        ))),
    ];
    for value in values {
        check_forms!(
            &value,
            NamedFields,
            NamedFieldsRef,
            NamedFieldsBuf,
            NamedFieldsView
        );
    }

    let values: Vec<MessageFields> = vec![
        MessageFields::new(Label::default(), None, 0),
        MessageFields::new(label("a"), Some(Label::default()), 7),
        MessageFields::new(Label::default(), Some(label("bc")), u32::MAX),
        MessageFields::new(label("one"), Some(label("two")), 3),
    ];
    for value in values {
        check_forms!(
            &value,
            MessageFields,
            MessageFieldsRef,
            MessageFieldsBuf,
            MessageFieldsView
        );
    }
}

#[test]
fn bytes() {
    assert_eq!(encode!(&label("a")), join(&[&le16(0), &bits(&[1]), b"a"]));

    // the header is 26 bytes, & the ends count from the end list at 10
    // [one: 8 bytes][two: 18 bytes][three: 11 bytes][four: no bytes][five: 10 bytes]
    assert_eq!(
        encode!(&present()),
        join(&[
            &le16(0),
            &bits(&[1, 2, 3, 4, 5]),
            &le32(24),
            &le32(42),
            &le32(53),
            &le32(53),
            &[1, 0, 0, 0, 2, 0, 0, 0],
            &UUID_BYTES,
            b"ab",
            &le16(0),
            &bits(&[1]),
            b"a",
            &le16(0),
            &bits(&[3]),
        ])
    );

    // a message is an entry of the tail of a struct
    // [three: u32][bits: two][ends: 1][one][two], where the end counts from the end list at 5
    let test_cases: Vec<(MessageFields, Vec<u8>)> = vec![
        (
            MessageFields::new(Label::default(), None, 7),
            join(&[&le32(7), &[0b0], &le32(4)]),
        ),
        // a message without fields is present with its bit
        (
            MessageFields::new(label("a"), Some(Label::default()), 7),
            join(&[&le32(7), &[0b1], &le32(15), &le16(0), &bits(&[1]), b"a"]),
        ),
        (
            MessageFields::new(Label::default(), Some(label("bc")), 7),
            join(&[&le32(7), &[0b1], &le32(4), &le16(0), &bits(&[1]), b"bc"]),
        ),
    ];
    for (value, expected) in test_cases {
        assert_eq!(encode!(&value), expected, "{value:?}");
    }
}

#[test]
fn validation() {
    let valid: Vec<u8> = encode!(&present());
    assert!(NamedFieldsRef::new(valid.as_slice()).is_ok());

    // a fixed-size struct field is exactly its size
    let test_cases: Vec<(Vec<u8>, bool)> = vec![
        (join(&[&le16(0), &bits(&[1]), &[0; 8]]), true),
        (join(&[&le16(0), &bits(&[1]), &[0; 7]]), false),
        (join(&[&le16(0), &bits(&[1]), &[0; 9]]), false),
        // a struct field of no size
        (join(&[&le16(0), &bits(&[4])]), true),
        (join(&[&le16(0), &bits(&[4]), &[0]]), false),
        // a message field with text that isn't UTF-8
        (
            join(&[&le16(0), &bits(&[3]), &le16(0), &bits(&[1]), b"a"]),
            true,
        ),
        (
            join(&[&le16(0), &bits(&[3]), &le16(0), &bits(&[1]), &[0xFF]]),
            false,
        ),
        // a message field with a header but no fields
        (join(&[&le16(0), &bits(&[3]), &le16(0), &bits(&[])]), false),
        // a field of the message itself, with an invalid field
        (join(&[&le16(0), &bits(&[5]), &le16(0), &bits(&[4])]), true),
        (
            join(&[&le16(0), &bits(&[5]), &le16(0), &bits(&[4]), &[0]]),
            false,
        ),
    ];
    for (bytes, is_valid) in test_cases {
        assert_eq!(
            NamedFieldsRef::new(bytes.as_slice()).is_ok(),
            is_valid,
            "bytes: {bytes:?}"
        );
    }

    // a message in the tail of a struct
    let test_cases: Vec<(Vec<u8>, bool)> = vec![
        (join(&[&le32(7), &[0b0], &le32(4)]), true),
        (
            join(&[&le32(7), &[0b0], &le32(14), &le16(0), &bits(&[])]),
            false,
        ),
        (
            join(&[&le32(7), &[0b0], &le32(15), &le16(0), &bits(&[1]), &[0xFF]]),
            false,
        ),
        // an absent message has an empty entry
        (
            join(&[&le32(7), &[0b0], &le32(4), &le16(0), &bits(&[1]), b"a"]),
            false,
        ),
        (
            join(&[&le32(7), &[0b1], &le32(4), &le16(0), &bits(&[1]), b"a"]),
            true,
        ),
    ];
    for (bytes, is_valid) in test_cases {
        assert_eq!(
            MessageFieldsRef::new(bytes.as_slice()).is_ok(),
            is_valid,
            "bytes: {bytes:?}"
        );
    }
}

#[test]
fn getters() {
    let value: NamedFields = present();
    let bytes: Vec<u8> = encode!(&value);
    let encoded: NamedFieldsRef<'_> = NamedFieldsRef::new(bytes.as_slice()).unwrap();
    assert_eq!(encoded.one().unwrap().decode(), Point::new(1, 2));
    assert_eq!(encoded.two().unwrap().two(), "ab");
    assert_eq!(encoded.three().unwrap().text(), Some("a"));
    assert!(encoded.four().is_some());
    assert_eq!(encoded.five().unwrap().one(), None);
    assert_eq!(encoded.five().unwrap().three().unwrap().text(), None);
    assert_eq!(value.five().unwrap().three(), Some(&Label::default()));

    for view in [
        NamedFieldsView::from(&value),
        NamedFieldsView::from(encoded),
    ] {
        assert_eq!(view.one().unwrap().y(), 2, "{view:?}");
        assert_eq!(view.two().unwrap().one(), uuid(), "{view:?}");
        assert_eq!(view.three().unwrap().text(), Some("a"), "{view:?}");
        assert!(view.five().unwrap().three().is_some(), "{view:?}");
        assert!(view.five().unwrap().five().is_none(), "{view:?}");
    }

    let value: MessageFields = MessageFields::new(label("a"), Some(label("bc")), 7);
    let bytes: Vec<u8> = encode!(&value);
    let encoded: MessageFieldsRef<'_> = MessageFieldsRef::new(bytes.as_slice()).unwrap();
    assert_eq!(encoded.one().text(), Some("a"));
    assert_eq!(encoded.two().unwrap().text(), Some("bc"));
    assert_eq!(encoded.three(), 7);
}

#[test]
fn setters() {
    let mut buf: NamedFieldsBuf = NamedFieldsBuf::try_from(&NamedFields::default()).unwrap();
    buf.set_three(&label("a")).unwrap();
    buf.set_one(&Point::new(1, 2)).unwrap();
    buf.set_five(&NamedFields::default().with_three(Some(Label::default())))
        .unwrap();
    buf.set_four(&Empty::new()).unwrap();
    buf.set_two(&SpecialTypes::new(uuid(), "ab".to_string()))
        .unwrap();
    assert_eq!(buf.as_bytes(), encode!(&present()));

    buf.set_three(&label("a longer text")).unwrap();
    buf.clear_four();
    assert_eq!(
        buf.decode(),
        present()
            .with_three(Some(label("a longer text")))
            .with_four(None)
    );

    // a boxed field is set & gotten as its value
    let mut native: NamedFields = NamedFields::default();
    assert_eq!(native.set_five(Some(Box::new(present()))), None);
    assert_eq!(native.five(), Some(&present()));
    assert_eq!(native.set_five(None), Some(Box::new(present())));

    // a message field of a struct is set by a buf
    let test_cases: Vec<(Label, Option<Label>)> = vec![
        (Label::default(), None),
        (label("x"), Some(Label::default())),
        (label("a longer text"), Some(label("another one"))),
    ];
    for (one, two) in test_cases {
        let start: MessageFields = MessageFields::new(label("a"), Some(label("bc")), 7);
        let mut buf: MessageFieldsBuf = MessageFieldsBuf::try_from(&start).unwrap();
        buf.set_one(&one).unwrap();
        match &two {
            Some(two) => buf.set_two(two).unwrap(),
            None => buf.clear_two(),
        }
        let expected: MessageFields = start.with_one(one).with_two(two);
        assert_eq!(buf.as_bytes(), encode!(&expected), "{expected:?}");
    }
}
