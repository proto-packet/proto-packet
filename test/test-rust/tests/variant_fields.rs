#[macro_use]
mod support;

use proto_packet::io::MapRef;
use proto_packet_test::structs::nested::Point;
use proto_packet_test::variants::fields::{
    VariantFields, VariantFieldsBuf, VariantFieldsRef, VariantFieldsView, VariantMessage,
    VariantMessageBuf, VariantMessageRef, VariantMessageView,
};
use proto_packet_test::variants::shapes::{
    Shape, ShapeBuf, ShapeRef, ShapeRefCase, ShapeView, ShapeViewCase,
};
use std::collections::BTreeMap;
use support::{bits, join, le16, le32};

#[test]
fn forms() {
    let values: Vec<VariantFields> = vec![
        VariantFields::new(Shape::Circle(5), None, 9),
        VariantFields::new(Shape::Circle(5), Some(Shape::Flag(true)), 9),
        VariantFields::new(
            Shape::Text(String::default()),
            Some(Shape::Text(String::default())),
            0,
        ),
        VariantFields::new(
            Shape::Square(Point::new(1, 2)),
            Some(Shape::Text("a longer text".to_string())),
            u8::MAX,
        ),
    ];
    for value in values {
        check_forms!(
            &value,
            VariantFields,
            VariantFieldsRef,
            VariantFieldsBuf,
            VariantFieldsView
        );
    }

    let values: Vec<VariantMessage> = vec![
        VariantMessage::default(),
        VariantMessage::default().with_one(Some(Shape::Flag(true))),
        VariantMessage::default()
            .with_one(Some(Shape::Circle(5)))
            .with_two(Some(vec![Shape::Flag(false), Shape::Text("a".to_string())]))
            .with_three(Some(BTreeMap::from([
                (Shape::Circle(1), Shape::Flag(true)),
                (Shape::Text("k".to_string()), Shape::Circle(2)),
            ]))),
    ];
    for value in values {
        check_forms!(
            &value,
            VariantMessage,
            VariantMessageRef,
            VariantMessageBuf,
            VariantMessageView
        );
    }
}

#[test]
fn bytes() {
    // a variant is an entry of the tail of a struct
    // [three: u8][ends: 1][one][two], with no bits, and the end counts from the end list at 1
    let test_cases: Vec<(VariantFields, Vec<u8>)> = vec![
        // an absent variant is an empty entry, with no presence bit
        (
            VariantFields::new(Shape::Circle(5), None, 9),
            join(&[&[9], &le32(10), &le16(1), &le32(5)]),
        ),
        (
            VariantFields::new(Shape::Circle(5), Some(Shape::Flag(true)), 9),
            join(&[&[9], &le32(10), &le16(1), &le32(5), &le16(4), &[1]]),
        ),
        // a present variant with a value of no bytes is still its tag
        (
            VariantFields::new(
                Shape::Text(String::default()),
                Some(Shape::Text(String::default())),
                9,
            ),
            join(&[&[9], &le32(6), &le16(3), &le16(3)]),
        ),
    ];
    for (value, expected) in test_cases {
        assert_eq!(encode!(&value), expected, "{value:?}");
    }

    // a variant is a value of a message
    assert_eq!(
        encode!(&VariantMessage::default().with_one(Some(Shape::Flag(true)))),
        join(&[&le16(0), &bits(&[1]), &le16(4), &[1]])
    );
}

#[test]
fn validation() {
    let test_cases: Vec<(Vec<u8>, bool)> = vec![
        (join(&[&[9], &le32(10), &le16(1), &le32(5)]), true),
        (
            join(&[&[9], &le32(10), &le16(1), &le32(5), &le16(4), &[1]]),
            true,
        ),
        // a variant that isn't optional is never empty
        (join(&[&[9], &le32(4)]), false),
        (join(&[&[9], &le32(4), &le16(4), &[1]]), false),
        // an invalid variant in each entry
        (join(&[&[9], &le32(10), &le16(0), &le32(5)]), false),
        (
            join(&[&[9], &le32(10), &le16(1), &le32(5), &le16(4), &[2]]),
            false,
        ),
        (join(&[&[9], &le32(10), &le16(1), &le32(5), &[4]]), false),
        // a case the variant doesn't have
        (join(&[&[9], &le32(6), &le16(8), &le16(9), &[0xFF]]), true),
    ];
    for (bytes, is_valid) in test_cases {
        assert_eq!(
            VariantFieldsRef::new(bytes.as_slice()).is_ok(),
            is_valid,
            "bytes: {bytes:?}"
        );
    }

    let test_cases: Vec<(Vec<u8>, bool)> = vec![
        (join(&[&le16(0), &bits(&[1]), &le16(4), &[1]]), true),
        (join(&[&le16(0), &bits(&[1]), &le16(4), &[2]]), false),
        // a variant field of a message is never empty
        (join(&[&le16(0), &bits(&[1])]), false),
    ];
    for (bytes, is_valid) in test_cases {
        assert_eq!(
            VariantMessageRef::new(bytes.as_slice()).is_ok(),
            is_valid,
            "bytes: {bytes:?}"
        );
    }
}

#[test]
fn getters() {
    let value: VariantFields = VariantFields::new(Shape::Circle(5), Some(Shape::Flag(true)), 9);
    let bytes: Vec<u8> = encode!(&value);
    let encoded: VariantFieldsRef<'_> = VariantFieldsRef::new(bytes.as_slice()).unwrap();
    assert_eq!(encoded.one().as_circle(), Some(5));
    assert_eq!(encoded.two().unwrap().as_flag(), Some(true));
    assert_eq!(encoded.three(), 9);
    for view in [
        VariantFieldsView::from(&value),
        VariantFieldsView::from(encoded),
    ] {
        assert_eq!(view.one().as_circle(), Some(5), "{view:?}");
        assert_eq!(view.two().unwrap().as_flag(), Some(true), "{view:?}");
    }

    let value: VariantFields = VariantFields::new(Shape::Circle(5), None, 9);
    let bytes: Vec<u8> = encode!(&value);
    let encoded: VariantFieldsRef<'_> = VariantFieldsRef::new(bytes.as_slice()).unwrap();
    assert_eq!(value.two(), None);
    assert!(encoded.two().is_none());
    assert!(VariantFieldsView::from(encoded).two().is_none());

    // a native map and its encoded map have the variant keys in the same order
    let ordered: Vec<Shape> = vec![
        Shape::Circle(256),
        Shape::Circle(1),
        Shape::Square(Point::new(0, 0)),
        Shape::Text("k".to_string()),
        Shape::Flag(true),
    ];
    let map: BTreeMap<Shape, Shape> = ordered
        .iter()
        .map(|key: &Shape| (key.clone(), key.clone()))
        .collect();
    assert_eq!(map.keys().cloned().collect::<Vec<Shape>>(), ordered);
    let value: VariantMessage = VariantMessage::default().with_three(Some(map));
    let bytes: Vec<u8> = encode!(&value);
    let encoded: VariantMessageRef<'_> = VariantMessageRef::new(bytes.as_slice()).unwrap();
    let three: MapRef<'_, Shape, Shape> = encoded.three().unwrap();
    let keys: Vec<Shape> = three
        .iter()
        .map(|(key, _): (ShapeRef<'_>, ShapeRef<'_>)| key.decode())
        .collect();
    assert_eq!(keys, ordered);
    for key in &ordered {
        let found: Option<ShapeRef<'_>> = three.get(key);
        assert_eq!(
            found.map(|found: ShapeRef<'_>| found.decode()).as_ref(),
            Some(key),
            "{key:?}"
        );
    }
    assert!(three.get(&Shape::Circle(7)).is_none());
}

#[test]
fn setters() {
    // a variant field of a struct is set by a buf
    let test_cases: Vec<(Shape, Option<Shape>)> = vec![
        (Shape::Flag(false), None),
        (
            Shape::Text("a longer text".to_string()),
            Some(Shape::Circle(1)),
        ),
        (Shape::Circle(1), Some(Shape::Text(String::default()))),
    ];
    for (one, two) in test_cases {
        let start: VariantFields = VariantFields::new(Shape::Circle(5), Some(Shape::Flag(true)), 9);
        let mut buf: VariantFieldsBuf = VariantFieldsBuf::try_from(&start).unwrap();
        buf.set_one(&one).unwrap();
        match &two {
            Some(two) => buf.set_two(two).unwrap(),
            None => buf.clear_two(),
        }
        let expected: VariantFields = start.with_one(one).with_two(two);
        assert_eq!(buf.as_bytes(), encode!(&expected), "{expected:?}");
    }

    let mut buf: VariantMessageBuf =
        VariantMessageBuf::try_from(&VariantMessage::default()).unwrap();
    buf.set_one(&Shape::Circle(5)).unwrap();
    buf.set_two(&[Shape::Flag(true)][..]).unwrap();
    buf.set_one(&Shape::Text("hi".to_string())).unwrap();
    let expected: VariantMessage = VariantMessage::default()
        .with_one(Some(Shape::Text("hi".to_string())))
        .with_two(Some(vec![Shape::Flag(true)]));
    assert_eq!(buf.as_bytes(), encode!(&expected));
    assert_eq!(buf.decode(), expected);
}

#[test]
fn keys_by_bytes() {
    // [keys end][keys: count, end, circle, text][values: end, flag, circle], where the end of
    // the keys counts from their ends and the end of the values from their start
    let circle: Vec<u8> = join(&[&le16(1), &le32(1)]);
    let text: Vec<u8> = join(&[&le16(3), b"k"]);
    let flag: Vec<u8> = join(&[&le16(4), &[1]]);
    let map = |first: &[u8], second: &[u8], one: &[u8], two: &[u8]| -> Vec<u8> {
        let keys: Vec<u8> = join(&[&le32(2), &le32(4 + first.len() as u32), first, second]);
        let values: Vec<u8> = join(&[&le32(4 + one.len() as u32), one, two]);
        join(&[&le32(4 + keys.len() as u32), &keys, &values])
    };
    assert!(MapRef::<Shape, Shape>::new(&map(&circle, &text, &flag, &circle)).is_ok());
    assert!(MapRef::<Shape, Shape>::new(&map(&text, &circle, &circle, &flag)).is_err());
}

#[test]
fn cases() {
    // the case of a ref and of a view can be matched on
    let values: Vec<Shape> = vec![
        Shape::Circle(5),
        Shape::Square(Point::new(1, 2)),
        Shape::Text("t".to_string()),
        Shape::Flag(true),
    ];
    for value in values {
        let bytes: Vec<u8> = encode!(&value);
        let encoded: ShapeRef<'_> = ShapeRef::new(bytes.as_slice()).unwrap();
        let from_ref: Option<Shape> = match encoded.case() {
            ShapeRefCase::Circle(radius) => Some(Shape::Circle(radius)),
            ShapeRefCase::Square(corner) => Some(Shape::Square(corner.decode())),
            ShapeRefCase::Text(text) => Some(Shape::Text(text.to_string())),
            ShapeRefCase::Flag(flag) => Some(Shape::Flag(flag)),
            ShapeRefCase::Unrecognized { .. } => None,
        };
        assert_eq!(from_ref.as_ref(), Some(&value));
        for view in [ShapeView::from(&value), ShapeView::from(encoded)] {
            let from_view: Option<Shape> = match view.case() {
                ShapeViewCase::Circle(radius) => Some(Shape::Circle(radius)),
                ShapeViewCase::Square(corner) => {
                    Some(Shape::Square(Point::new(corner.x(), corner.y())))
                }
                ShapeViewCase::Text(text) => Some(Shape::Text(text.to_string())),
                ShapeViewCase::Flag(flag) => Some(Shape::Flag(flag)),
                ShapeViewCase::Unrecognized { .. } => None,
            };
            assert_eq!(from_view.as_ref(), Some(&value), "{view:?}");
        }
    }

    // a case the variant doesn't have is unrecognized, with its tag number and its value
    let bytes: Vec<u8> = join(&[&le16(9), &[1, 2]]);
    let encoded: ShapeRef<'_> = ShapeRef::new(bytes.as_slice()).unwrap();
    let native: Shape = encoded.decode();
    for case in [
        encoded.case(),
        match ShapeView::from(encoded).case() {
            ShapeViewCase::Unrecognized { tag_number, value } => {
                ShapeRefCase::Unrecognized { tag_number, value }
            }
            _ => ShapeRefCase::Flag(false),
        },
    ] {
        assert!(
            matches!(case, ShapeRefCase::Unrecognized { tag_number, value: [1, 2] } if tag_number.get() == 9),
            "{case:?}"
        );
    }
    assert!(
        matches!(ShapeView::from(&native).case(), ShapeViewCase::Unrecognized { tag_number, value: [1, 2] } if tag_number.get() == 9)
    );
}

#[test]
fn buf_setters() {
    // a setter of a buf replaces the case and its value
    let mut buf: ShapeBuf = ShapeBuf::try_from(&Shape::Circle(5)).unwrap();
    let values: Vec<Shape> = vec![
        Shape::Text("a longer text".to_string()),
        Shape::Square(Point::new(1, 2)),
        Shape::Flag(true),
        Shape::Circle(7),
    ];
    for value in values {
        match &value {
            Shape::Circle(radius) => buf.set_circle(*radius),
            Shape::Square(corner) => buf.set_square(corner),
            Shape::Text(text) => buf.set_text(text.as_str()),
            Shape::Flag(flag) => buf.set_flag(*flag),
            Shape::Unrecognized(_) => unreachable!(),
        }
        .unwrap();
        assert_eq!(buf.as_bytes(), encode!(&value), "{value:?}");
        assert_eq!(buf.decode(), value);
    }
}

#[test]
fn order() {
    // the order of a variant is the order of its bytes, which are compared without writing them
    let unrecognized = |tag: u16, value: &[u8]| -> Shape {
        Shape::decode_from_slice(join(&[&le16(tag), value]).as_slice()).unwrap()
    };
    let shapes: Vec<Shape> = vec![
        Shape::Circle(1),
        Shape::Circle(256),
        Shape::Square(Point::new(1, 2)),
        Shape::Square(Point::new(2, 1)),
        Shape::Text(String::default()),
        Shape::Text("b".to_string()),
        Shape::Text("ab".to_string()),
        Shape::Flag(false),
        Shape::Flag(true),
        unrecognized(9, &[1, 2]),
        unrecognized(9, &[1]),
        unrecognized(256, &[]),
    ];
    for a in &shapes {
        for b in &shapes {
            assert_eq!(a.cmp(b), encode!(a).cmp(&encode!(b)), "{a:?} {b:?}");
        }
    }

    // a message with variant fields is ordered by its bytes too
    let messages: Vec<VariantMessage> = shapes
        .iter()
        .map(|shape: &Shape| VariantMessage::default().with_one(Some(shape.clone())))
        .chain([
            VariantMessage::default(),
            VariantMessage::default().with_two(Some(shapes.clone())),
            VariantMessage::default().with_two(Some(shapes[..2].to_vec())),
        ])
        .collect();
    for a in &messages {
        for b in &messages {
            assert_eq!(a.cmp(b), encode!(a).cmp(&encode!(b)), "{a:?} {b:?}");
        }
    }
}
