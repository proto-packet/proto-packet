#[macro_use]
mod support;

use proto_packet::service::{Format, Service};
use proto_packet_test::renames::{
    Camel, Finder, FinderService, Labeled, LabeledBuf, LabeledRef, LabeledView, Node, NodeLink,
    NodeLinkBuf, NodeLinkRef, NodeLinkView, Tone, Value, ValueBuf, ValueRef, ValueView, Vec3,
    Vec3Buf, Vec3Ref, Vec3View,
};
use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

#[test]
fn renamed_structs() {
    // a renamed type has its forms & its module by its name in Rust, & so does a renamed field
    let value: Vec3 = Vec3::new(1, 2, 3).with_first(4).with_y_setter(5);
    assert_eq!((value.first(), value.y(), value.y_setter()), (4, 2, 5));
    check_forms!(&value, Vec3, Vec3Ref, Vec3Buf, Vec3View, "renames.Coords");

    // a struct named like a form of another type is fine when it is renamed
    let link: NodeLink = NodeLink::new(Node::new(7));
    assert_eq!(link.node().value(), 7);
    check_forms!(
        &link,
        NodeLink,
        NodeLinkRef,
        NodeLinkBuf,
        NodeLinkView,
        "renames.NodeRef"
    );
}

#[test]
fn renamed_mixed_case_field() {
    // a mixed-case field renamed to snake case is snake case in Rust, & its schema name in serde
    let value: Camel = Camel::new(7);
    assert_eq!(value.foo_bar(), 7);
    assert_eq!(support::check_serde(&value), r#"{"fooBar":7}"#);
}

#[test]
fn renamed_messages() {
    // a field of a renamed type has its type by its name in Rust
    let value: Labeled = Labeled::default()
        .with_title(Some("a".to_string()))
        .with_link(Some(NodeLink::new(Node::new(3))));
    assert_eq!(value.title(), Some("a"));
    check_forms!(&value, Labeled, LabeledRef, LabeledBuf, LabeledView);

    // the serde forms have the names of the schema
    assert_eq!(
        serde_json::to_string(&value).unwrap(),
        r#"{"name":"a","link":{"node":{"value":3}}}"#
    );
    assert_eq!(
        serde_json::from_str::<Labeled>(r#"{"name":"a","link":{"node":{"value":3}}}"#).unwrap(),
        value
    );
}

#[test]
fn renamed_cases() {
    // a renamed case of an enum keeps its name in the schema in its serde form
    assert_eq!(serde_json::to_string(&Tone::Deep).unwrap(), r#""Dark""#);
    assert_eq!(
        serde_json::from_str::<Tone>(r#""Dark""#).unwrap(),
        Tone::Deep
    );

    // a case named like the case of unrecognized tag numbers is fine when it is renamed
    let values: [Value; 2] = [Value::Int(5), Value::Unknown(6)];
    for value in &values {
        check_forms!(value, Value, ValueRef, ValueBuf, ValueView);
    }
    assert_eq!(values[0].as_int(), Some(5));
    assert_eq!(values[1].as_unknown(), Some(6));
    assert_eq!(
        serde_json::to_string(&values[1]).unwrap(),
        r#"{"Unrecognized":6}"#
    );
}

/// The finder of the tests.
#[derive(Debug, Default)]
struct TestFinder;

impl Finder for TestFinder {
    async fn find(&self, request: u32) -> Result<u32, proto_packet::service::ServiceError> {
        Ok(request * 2)
    }
}

/// Runs the `future`, which never waits, to its end.
fn run<F>(future: F) -> F::Output
where
    F: Future,
{
    let mut future = pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("the future waits"),
    }
}

#[test]
fn renamed_services() {
    // a renamed service & call keep their names in the schema as the names of the calls
    assert_eq!(FinderService::<TestFinder>::NAME, "renames.Lookup");
    assert_eq!(FinderService::<TestFinder>::CALLS, ["get"]);
    let service: FinderService<TestFinder> = FinderService::new(TestFinder);
    let response: Vec<u8> = run(service.handle("get", Format::Json, b"21")).unwrap();
    assert_eq!(response, b"42");
}
