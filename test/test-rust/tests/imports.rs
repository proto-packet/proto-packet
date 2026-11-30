#[macro_use]
mod support;

use proto_packet_test::boxing::Point as BoxingPoint;
use proto_packet_test::imports::{Aliases, AliasesBuf, AliasesRef, AliasesView};
use proto_packet_test::messages::empty::Empty as EmptyMessage;
use proto_packet_test::structs::empty::Empty;
use proto_packet_test::structs::nested::Point;

#[test]
fn aliases() {
    // an import with an alias is the type it names
    let values: Vec<Aliases> = vec![
        Aliases::default(),
        Aliases::default()
            .with_empty_struct(Some(Empty::new()))
            .with_empty_message(Some(EmptyMessage::default()))
            .with_point(Some(Point::new(1, 2)))
            .with_boxing_point(Some(BoxingPoint::new(-3, 4))),
    ];
    for value in values {
        check_forms!(&value, Aliases, AliasesRef, AliasesBuf, AliasesView);
    }
}
