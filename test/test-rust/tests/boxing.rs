#[macro_use]
mod support;

use proto_packet::io::Element;
use proto_packet_test::boxing::{
    BoxedFields, BoxedFieldsBuf, BoxedFieldsRef, BoxedFieldsView, BoxedMessage, BoxedMessageBuf,
    BoxedMessageRef, BoxedMessageView, BoxedPoint, BoxedPointBuf, BoxedPointRef, BoxedPointView,
    BoxedPoints, BoxedPointsBuf, BoxedPointsRef, BoxedPointsView, BoxedVariant, BoxedVariantBuf,
    BoxedVariantRef, BoxedVariantView, Chain, ChainBuf, ChainRef, ChainView, Color, Expression,
    ExpressionBuf, ExpressionBuilder, ExpressionRef, ExpressionView, Fork, ForkBuf, ForkRef,
    ForkView, LargeMessage, LargeStruct, LargeStructMut, LargeStructViewMut, LargeVariant, Link,
    LinkBuf, LinkRef, LinkView, Node, NodeBuf, NodeBuilder, NodeRef, NodeView, Point, Tree,
    TreeBuf, TreeRef, TreeView,
};
use support::{bits, join, le16};

/// Creates the list of nodes of the `values`, in order.
fn nodes(values: &[u32]) -> Node {
    let (last, rest) = values.split_last().unwrap();
    rest.iter()
        .rev()
        .fold(Node::new(*last, None), |next: Node, value: &u32| {
            Node::new(*value, Some(Box::new(next)))
        })
}

#[test]
fn boxed_fields() {
    for value in [
        BoxedFields::new(
            Box::new(Point::new(1, 2)),
            None,
            Box::new([3, 4, 5]),
            None,
            Color::Red,
        ),
        BoxedFields::new(
            Box::new(Point::new(-1, 0)),
            Some(Box::new(Point::new(6, 7))),
            Box::new([0; 3]),
            Some(Box::new(["a".to_string(), String::default()])),
            Color::Red,
        ),
    ] {
        check_forms!(
            &value,
            BoxedFields,
            BoxedFieldsRef,
            BoxedFieldsBuf,
            BoxedFieldsView
        );
    }

    // the getters hide the box, and the constructor and the setters take it
    let mut value: BoxedFields = BoxedFields::new(
        Box::new(Point::new(1, 2)),
        None,
        Box::new([3, 4, 5]),
        None,
        Color::Red,
    );
    assert_eq!(*value.one(), Point::new(1, 2));
    assert_eq!(value.set_two(Some(Box::new(Point::new(8, 9)))), None);
    assert_eq!(value.two(), Some(&Point::new(8, 9)));
    assert_eq!(
        value.set_one(Box::new(Point::new(0, 0))),
        Box::new(Point::new(1, 2))
    );
}

#[test]
fn boxed_point() {
    // a box doesn't change the encoding
    let point: Point = Point::new(5, -5);
    let value: BoxedPoint = BoxedPoint::new(Box::new(point));
    let bytes: Vec<u8> = check_forms!(
        &value,
        BoxedPoint,
        BoxedPointRef,
        BoxedPointBuf,
        BoxedPointView
    );
    assert_eq!(bytes, encode!(&point));

    for value in [
        BoxedPoints::new(Vec::default()),
        BoxedPoints::new(vec![
            BoxedPoint::new(Box::new(point)),
            BoxedPoint::new(Box::new(Point::new(0, 1))),
        ]),
    ] {
        check_forms!(
            &value,
            BoxedPoints,
            BoxedPointsRef,
            BoxedPointsBuf,
            BoxedPointsView
        );
    }
    assert_eq!(<BoxedPoint as Element>::SIZE, Some(8));
}

#[test]
fn node() {
    for value in [nodes(&[1]), nodes(&[1, 2, 3])] {
        check_forms!(&value, Node, NodeRef, NodeBuf, NodeView);
    }

    let value: Node = nodes(&[1, 2]);
    assert_eq!(value.next().map(Node::value), Some(2));

    // a builder of a node borrows the builder of the next one
    let last: NodeBuilder<'_> = NodeBuilder {
        value: 2,
        next: None,
    };
    let first: NodeBuilder<'_> = NodeBuilder {
        value: 1,
        next: Some(&last),
    };
    assert_eq!(encode!(&first), encode!(&value));
}

#[test]
fn fork() {
    let leaf: Fork = Fork::new(1, None);
    for value in [
        leaf.clone(),
        Fork::new(
            0,
            Some(Box::new([
                leaf.clone(),
                Fork::new(2, Some(Box::new([leaf.clone(), leaf]))),
            ])),
        ),
    ] {
        check_forms!(&value, Fork, ForkRef, ForkBuf, ForkView);
    }
}

#[test]
fn chain() {
    // a loop of types ends at a case without a value
    let link = |value: u32, rest: Chain| -> Chain { Chain::Next(Box::new(Link::new(value, rest))) };
    for value in [
        Chain::End,
        link(1, Chain::End),
        link(1, link(2, Chain::End)),
    ] {
        check_forms!(&value, Chain, ChainRef, ChainBuf, ChainView);
        let value: Link = Link::new(u32::MAX, value);
        check_forms!(&value, Link, LinkRef, LinkBuf, LinkView);
    }
}

#[test]
fn boxed_message() {
    for value in [
        BoxedMessage::default(),
        BoxedMessage::default()
            .with_one(Some(Box::new(Point::new(1, 2))))
            .with_two(Some(Box::new([3, 4])))
            .with_three(Some(Box::new(None))),
        BoxedMessage::default().with_three(Some(Box::new(Some(Point::new(0, 0))))),
    ] {
        check_forms!(
            &value,
            BoxedMessage,
            BoxedMessageRef,
            BoxedMessageBuf,
            BoxedMessageView
        );
    }
}

#[test]
fn tree() {
    let leaf: Tree = Tree::default().with_value(Some(1));
    for value in [
        Tree::default(),
        leaf.clone(),
        Tree::default()
            .with_value(Some(0))
            .with_left(Some(Box::new(leaf.clone())))
            .with_right(Some(Box::new(
                Tree::default().with_left(Some(Box::new(leaf))),
            ))),
    ] {
        check_forms!(&value, Tree, TreeRef, TreeBuf, TreeView);
    }
}

#[test]
fn boxed_variant() {
    for value in [
        BoxedVariant::One(Box::new(Point::new(1, 2))),
        BoxedVariant::Two(Box::new([3, 4])),
        BoxedVariant::Three(Box::new(None)),
        BoxedVariant::Three(Box::new(Some(Point::new(5, 6)))),
    ] {
        check_forms!(
            &value,
            BoxedVariant,
            BoxedVariantRef,
            BoxedVariantBuf,
            BoxedVariantView
        );
    }

    // a box doesn't change the encoding: [tag][value]
    let bytes: Vec<u8> = encode!(&BoxedVariant::One(Box::new(Point::new(1, 2))));
    assert_eq!(bytes, [&[1, 0][..], &encode!(&Point::new(1, 2))].concat());
}

#[test]
fn expression() {
    let one: Expression = Expression::Number(1);
    let negate: Expression = Expression::Negate(Box::new(one.clone()));
    for value in [
        one.clone(),
        negate.clone(),
        Expression::Pair(Box::new([negate.clone(), Expression::Number(-2)])),
        Expression::All(Vec::default()),
        Expression::All(vec![one.clone(), negate.clone()]),
    ] {
        check_forms!(
            &value,
            Expression,
            ExpressionRef,
            ExpressionBuf,
            ExpressionView
        );
    }
    assert_eq!(negate.as_negate(), Some(&one));

    // a builder of an expression borrows the builder of the expression it holds
    let number: ExpressionBuilder<'_> = ExpressionBuilder::Number(1);
    let builder: ExpressionBuilder<'_> = ExpressionBuilder::Negate(&number);
    check_builder!(&builder, &negate);
}

#[test]
fn large_arrays() {
    // a boxed array is decoded straight into its `Box`, so an array larger than the stack of a
    // test thread is decoded
    let array: Vec<u8> = (0..4_194_304).map(|index: usize| index as u8).collect();

    let value: LargeStruct = LargeStruct::decode_from_slice(array.as_slice()).unwrap();
    assert_eq!(value.large().as_slice(), array.as_slice());
    assert_eq!(encode!(&value), array);

    let bytes: Vec<u8> = join(&[&le16(0), &bits(&[1]), array.as_slice()]);
    let value: LargeMessage = LargeMessage::decode_from_slice(bytes.as_slice()).unwrap();
    assert_eq!(
        value
            .large()
            .map(|large: &[u8; 4_194_304]| large.as_slice()),
        Some(array.as_slice())
    );
    assert_eq!(encode!(&value), bytes);

    let bytes: Vec<u8> = join(&[&le16(1), array.as_slice()]);
    let value: LargeVariant = LargeVariant::decode_from_slice(bytes.as_slice()).unwrap();
    assert_eq!(
        value
            .as_large()
            .map(|large: &[u8; 4_194_304]| large.as_slice()),
        Some(array.as_slice())
    );
    assert_eq!(encode!(&value), bytes);
}

#[test]
fn large_array_setters() {
    // a boxed array is set from its `Box`, so an array larger than the stack of a thread is set
    let array: Vec<u8> = (0..4_194_304).map(|index: usize| index as u8).collect();
    let boxed = |byte: u8| -> Box<[u8; 4_194_304]> {
        vec![byte; 4_194_304].into_boxed_slice().try_into().unwrap()
    };
    let is_all = |bytes: &[u8], byte: u8| bytes.iter().all(|value: &u8| *value == byte);

    let mut value: LargeStruct = LargeStruct::decode_from_slice(array.as_slice()).unwrap();
    let previous: Box<[u8; 4_194_304]> = value.set_large(boxed(1));
    assert_eq!(previous.as_slice(), array.as_slice());
    LargeStructViewMut::from(&mut value).set_large(boxed(2));
    assert!(is_all(value.large(), 2));

    let mut bytes: Vec<u8> = array.clone();
    let encoded: LargeStructMut<'_> = LargeStructMut::new(bytes.as_mut_slice()).unwrap();
    LargeStructViewMut::from(encoded).set_large(boxed(3));
    assert!(is_all(bytes.as_slice(), 3));
}

#[test]
fn large_arrays_serde() {
    // a boxed array is read straight into its `Box` through serde too, by name and by tag number
    let array: Vec<u8> = (0..4_194_304).map(|index: usize| index as u8).collect();

    let value: LargeStruct = LargeStruct::decode_from_slice(array.as_slice()).unwrap();
    let json: String = serde_json::to_string(&value).unwrap();
    assert!(serde_json::from_str::<LargeStruct>(&json).unwrap() == value);
    let postcard: Vec<u8> = postcard::to_stdvec(&value).unwrap();
    assert!(postcard::from_bytes::<LargeStruct>(&postcard).unwrap() == value);

    let bytes: Vec<u8> = join(&[&le16(0), &bits(&[1]), array.as_slice()]);
    let value: LargeMessage = LargeMessage::decode_from_slice(bytes.as_slice()).unwrap();
    let json: String = serde_json::to_string(&value).unwrap();
    assert!(serde_json::from_str::<LargeMessage>(&json).unwrap() == value);
    let by_tag: String = json.replacen(r#""large""#, r#""1""#, 1);
    assert!(serde_json::from_str::<LargeMessage>(&by_tag).unwrap() == value);

    let bytes: Vec<u8> = join(&[&le16(1), array.as_slice()]);
    let value: LargeVariant = LargeVariant::decode_from_slice(bytes.as_slice()).unwrap();
    let json: String = serde_json::to_string(&value).unwrap();
    assert!(serde_json::from_str::<LargeVariant>(&json).unwrap() == value);
}
