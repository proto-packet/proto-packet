#[macro_use]
mod support;

use proto_packet_test::generic_names::messages::{
    A as AMessage, ABuf as AMessageBuf, ARef as AMessageRef, AView as AMessageView,
};
use proto_packet_test::generic_names::structs::{
    A as AStruct, ABuf as AStructBuf, ARef as AStructRef, AView as AStructView,
};
use proto_packet_test::generic_names::variants::{A, ABuf, ARef, AView, E, EBuf, ERef, EView};
use support::check_serde;

#[test]
fn generic_names() {
    // a type can be named like the generic param of a visitor, which doesn't hide it
    let value: AStruct = AStruct::new(1);
    check_forms!(&value, AStruct, AStructRef, AStructBuf, AStructView);
    assert_eq!(check_serde(&value), r#"{"one":1}"#);

    let value: AMessage = AMessage::default().with_one(Some(1));
    check_forms!(&value, AMessage, AMessageRef, AMessageBuf, AMessageView);
    assert_eq!(check_serde(&value), r#"{"one":1}"#);

    check_forms!(&A::One(1), A, ARef, ABuf, AView);
    assert_eq!(check_serde(&A::One(1)), r#"{"One":1}"#);
    for value in [E::None, E::One(2)] {
        check_forms!(&value, E, ERef, EBuf, EView);
        check_serde(&value);
    }
}
