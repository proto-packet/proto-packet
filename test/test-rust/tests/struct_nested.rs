#[macro_use]
mod support;

use proto_packet::types::Uuid;
use proto_packet_test::structs::nested::{
    Point, PointBuf, PointMut, PointRef, PointView, PointViewMut, StructFields, StructFieldsBuf,
    StructFieldsMut, StructFieldsRef, StructFieldsView, StructFieldsViewMut,
};
use proto_packet_test::structs::types::SpecialTypes;
use support::{UUID_BYTES, join, le32, uuid};

/// Creates a `SpecialTypes` with the `text`.
fn special(text: &str) -> SpecialTypes {
    SpecialTypes::new(uuid(), text.to_string())
}

/// The `StructFields` with every field present.
fn present() -> StructFields {
    StructFields::new(
        Point::new(1, 2),
        Some(Point::new(3, 4)),
        special("ab"),
        Some(SpecialTypes::new(Uuid::nil(), String::default())),
    )
}

/// The `StructFields` with every optional field absent.
fn absent() -> StructFields {
    StructFields::new(Point::new(1, 2), None, special("ab"), None)
}

#[test]
fn forms() {
    let points: Vec<Point> = vec![
        Point::new(0, 0),
        Point::new(1, 2),
        Point::new(u32::MAX, u32::MAX),
    ];
    for value in points {
        check_forms!(&value, Point, PointRef, PointBuf, PointView);
    }

    let values: Vec<StructFields> = vec![
        present(),
        absent(),
        StructFields::new(Point::new(0, 0), Some(Point::new(0, 0)), special(""), None),
        StructFields::new(
            Point::new(9, 9),
            None,
            special("a longer string"),
            Some(special("another")),
        ),
    ];
    for value in values {
        check_forms!(
            &value,
            StructFields,
            StructFieldsRef,
            StructFieldsBuf,
            StructFieldsView
        );
    }
}

#[test]
fn bytes() {
    assert_eq!(encode!(&Point::new(1, 2)), [1, 0, 0, 0, 2, 0, 0, 0]);

    // [one: Point][two: Point][bits: two, four][ends: 1][three][four]
    // the end list is at 17 and ends the header at 21, and `three` is 18 bytes, so it ends 22 after
    // the start of the end list
    let test_cases: Vec<(StructFields, Vec<u8>)> = vec![
        (
            present(),
            join(&[
                &[1, 0, 0, 0, 2, 0, 0, 0],
                &[3, 0, 0, 0, 4, 0, 0, 0],
                &[0b11],
                &le32(22),
                &UUID_BYTES,
                b"ab",
                &[0; 16],
            ]),
        ),
        (
            absent(),
            join(&[
                &[1, 0, 0, 0, 2, 0, 0, 0],
                &[0; 8],
                &[0b00],
                &le32(22),
                &UUID_BYTES,
                b"ab",
            ]),
        ),
    ];

    for (value, expected) in test_cases {
        assert_eq!(encode!(&value), expected, "{value:?}");
    }
}

#[test]
fn validation() {
    let test_cases: &[(&[u8], bool)] = &[
        (&[1, 0, 0, 0, 2, 0, 0, 0], true),
        (&[1, 0, 0, 0, 2, 0, 0], false),
        (&[1, 0, 0, 0, 2, 0, 0, 0, 0], false),
        (&[], false),
    ];
    for (bytes, is_valid) in test_cases {
        assert_eq!(PointRef::new(bytes).is_ok(), *is_valid, "bytes: {bytes:?}");
    }

    let valid: Vec<u8> = encode!(&present());
    assert!(StructFieldsRef::new(valid.as_slice()).is_ok());

    // the end of `three` replaces the one at offset 17 of the struct with every field present,
    // where an end counts from the end list
    let test_cases: &[(u32, bool)] = &[
        (22, true),
        (20, true),
        (3, false),
        (19, false),
        (39, false),
        (u32::MAX, false),
    ];
    for (end, is_valid) in test_cases {
        let mut bytes: Vec<u8> = valid.clone();
        bytes[17..21].copy_from_slice(&le32(*end));
        assert_eq!(
            StructFieldsRef::new(bytes.as_slice()).is_ok(),
            *is_valid,
            "end: {end}"
        );
    }

    // an invalid struct inside the struct
    let mut bytes: Vec<u8> = valid.clone();
    bytes[37] = 0xFF;
    assert!(StructFieldsRef::new(bytes.as_slice()).is_err());
    // a header that is cut short
    assert!(StructFieldsRef::new(&valid[..20]).is_err());
}

#[test]
fn getters() {
    let bytes: Vec<u8> = encode!(&present());
    let encoded: StructFieldsRef<'_> = StructFieldsRef::new(bytes.as_slice()).unwrap();
    assert_eq!(encoded.one().x(), 1);
    assert_eq!(encoded.one().y(), 2);
    assert_eq!(encoded.two().unwrap().decode(), Point::new(3, 4));
    assert_eq!(encoded.three().two(), "ab");
    assert_eq!(encoded.four().unwrap().one(), Uuid::nil());
    assert_eq!(encoded.four().unwrap().two(), "");

    let value: StructFields = present();
    let view: StructFieldsView<'_> = StructFieldsView::from(&value);
    assert_eq!(view.one().x(), 1);
    assert_eq!(view.three().two(), "ab");
    assert_eq!(view.two().map(|two: PointView<'_>| two.y()), Some(4));
}

#[test]
fn setters() {
    let expected: Point = Point::new(7, 8);
    let mut native: Point = Point::new(1, 2);
    let mut buf: PointBuf = PointBuf::from(&Point::new(1, 2));
    let views: [PointViewMut<'_>; 2] = [
        PointViewMut::from(&mut native),
        PointViewMut::from(&mut buf),
    ];
    for mut view in views {
        view.set_x(7);
        view.set_y(8);
    }
    assert_eq!(native, expected);
    assert_eq!(buf, expected);
    let mut bytes: Vec<u8> = encode!(&Point::new(1, 2));
    let mut point: PointMut<'_> = PointMut::new(bytes.as_mut_slice()).unwrap();
    point.set_x(7);
    point.set_y(8);
    assert_eq!(bytes, encode!(&expected));

    // a struct field in the header is set in place
    let mut bytes: Vec<u8> = encode!(&present());
    let mut fields: StructFieldsMut<'_> = StructFieldsMut::new(bytes.as_mut_slice()).unwrap();
    fields.set_one(&Point::new(5, 6));
    fields.set_two(None);
    assert_eq!(
        bytes,
        encode!(&present().with_one(Point::new(5, 6)).with_two(None))
    );

    // a struct field in the tail is set by a buf
    let test_cases: Vec<(SpecialTypes, Option<SpecialTypes>)> = vec![
        (special(""), None),
        (special("x"), Some(special(""))),
        (special("a longer string"), Some(special("another one"))),
    ];
    for (three, four) in test_cases {
        let mut buf: StructFieldsBuf = StructFieldsBuf::try_from(&present()).unwrap();
        buf.set_three(&three).unwrap();
        match &four {
            Some(four) => buf.set_four(four).unwrap(),
            None => buf.clear_four(),
        }
        let expected: StructFields = present().with_three(three).with_four(four);
        assert_eq!(buf.as_bytes(), encode!(&expected), "{expected:?}");
    }

    let mut native: StructFields = absent();
    let mut buf: StructFieldsBuf = StructFieldsBuf::try_from(&absent()).unwrap();
    let views: [StructFieldsViewMut<'_>; 2] = [
        StructFieldsViewMut::from(&mut native),
        StructFieldsViewMut::from(&mut buf),
    ];
    for mut view in views {
        view.set_one(Point::new(5, 6));
        view.set_two(Some(Point::new(7, 8)));
    }
    let expected: StructFields = absent()
        .with_one(Point::new(5, 6))
        .with_two(Some(Point::new(7, 8)));
    assert_eq!(native, expected);
    assert_eq!(buf.decode(), expected);
}
