#[macro_use]
mod support;

use proto_packet_test::renames::{
    Labeled, LabeledBuf, LabeledRef, LabeledView, Node, NodeLink, NodeLinkBuf, NodeLinkRef,
    NodeLinkView, Tone, Value, ValueBuf, ValueRef, ValueView, Vec3, Vec3Buf, Vec3Ref, Vec3View,
};

#[test]
fn renamed_structs() {
    // a renamed type has its forms & its module by its name in Rust, & so does a renamed field
    let value: Vec3 = Vec3::new(1, 2, 3).with_first(4).with_y_setter(5);
    assert_eq!((value.first(), value.y(), value.y_setter()), (4, 2, 5));
    check_forms!(&value, Vec3, Vec3Ref, Vec3Buf, Vec3View);

    // a struct named like a form of another type is fine when it is renamed
    let link: NodeLink = NodeLink::new(Node::new(7));
    assert_eq!(link.node().value(), 7);
    check_forms!(&link, NodeLink, NodeLinkRef, NodeLinkBuf, NodeLinkView);
}

#[test]
fn renamed_messages() {
    // a field of a renamed type has its type by its name in Rust
    let value: Labeled = Labeled::default()
        .with_title(Some("a".to_string()))
        .with_link(Some(NodeLink::new(Node::new(3))));
    assert_eq!(value.title(), Some("a"));
    check_forms!(&value, Labeled, LabeledRef, LabeledBuf, LabeledView);
}

#[test]
fn renamed_cases() {
    // a renamed case of an enum keeps its tag number
    assert_eq!(Tone::Deep.tag_number().get(), 2);

    // a case named like the case of unrecognized tag numbers is fine when it is renamed
    let values: [Value; 2] = [Value::Int(5), Value::Unknown(6)];
    for value in &values {
        check_forms!(value, Value, ValueRef, ValueBuf, ValueView);
    }
    assert_eq!(values[0].as_int(), Some(5));
    assert_eq!(values[1].as_unknown(), Some(6));
}
