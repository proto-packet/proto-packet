#[macro_use]
mod support;

use proto_packet_test::structs::nested::Point;
use proto_packet_test::variants::shapes::{
    Empty, EmptyBuf, EmptyRef, EmptyView, Shape, ShapeBuf, ShapeRef, ShapeTwo, ShapeTwoBuf,
    ShapeTwoRef, ShapeTwoView, ShapeView,
};
use support::s;

#[test]
fn forms() {
    let shapes: [ShapeTwo; 5] = [
        ShapeTwo::Circle(5),
        ShapeTwo::Square(Point::new(1, 2)),
        ShapeTwo::Text(s("a")),
        ShapeTwo::Flag(true),
        ShapeTwo::Polygon(vec![3, 4]),
    ];
    for value in &shapes {
        let bytes: Vec<u8> = check_forms!(value, ShapeTwo, ShapeTwoRef, ShapeTwoBuf, ShapeTwoView);

        // a variant with fewer cases keeps the cases it doesn't have
        let value: Shape = Shape::decode_from_slice(&bytes).unwrap();
        assert_eq!(
            check_forms!(&value, Shape, ShapeRef, ShapeBuf, ShapeView),
            bytes
        );

        // a variant without cases keeps every case
        let value: Empty = Empty::decode_from_slice(&bytes).unwrap();
        assert_eq!(
            check_forms!(&value, Empty, EmptyRef, EmptyBuf, EmptyView),
            bytes
        );
    }
}
