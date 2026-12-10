//! Each test that uses a deprecated element expects the deprecated lint, so a missing
//! `#[deprecated]` fails the build. A deprecated type is named by its path, since its import is
//! a use too.

#[macro_use]
mod support;

use proto_packet::service::ServiceError;
use proto_packet_test::deprecated::{
    Amount, Holder, HolderBuf, HolderRef, HolderView, Keyword, Label, LabelBuf, LabelBuilder,
    Level, Pinger, PingerService, Sizes,
};

/// An implementation of the service with a deprecated call, which implements the call without a
/// warning.
#[derive(Debug, Default)]
struct TestPinger;

impl Pinger for TestPinger {
    type Context = ();

    async fn ping(&self, _context: &(), request: u8) -> Result<u8, ServiceError> {
        Ok(request)
    }

    async fn old_ping(&self, _context: &(), request: u8) -> Result<u8, ServiceError> {
        Ok(request + 1)
    }
}

#[test]
#[expect(deprecated)]
fn deprecated_struct() {
    let point: proto_packet_test::deprecated::OldPoint =
        proto_packet_test::deprecated::OldPoint::new(1);
    assert_eq!(point.x(), 1);
}

#[test]
#[expect(deprecated)]
fn deprecated_struct_in_a_struct() {
    // a struct that holds a deprecated struct isn't deprecated itself
    let holder: Holder = Holder::new(proto_packet_test::deprecated::OldPoint::new(1));
    assert_eq!(holder.point().x(), 1);
    assert_eq!(
        check_forms!(&holder, Holder, HolderRef, HolderBuf, HolderView),
        [1]
    );
}

#[test]
#[expect(deprecated)]
fn deprecated_message() {
    let label: proto_packet_test::deprecated::OldLabel =
        proto_packet_test::deprecated::OldLabel::default().with_text(Some("a".to_string()));
    assert_eq!(label.text(), Some("a"));
}

#[test]
fn fields() {
    // a field that isn't deprecated has no warning
    let sizes: Sizes = Sizes::new(1, 2, Vec::default());
    assert_eq!(sizes.width(), 1);
    let label: Label = Label::default().with_text(Some("a".to_string()));
    assert_eq!(label.text(), Some("a"));

    // a field named like the keyword isn't deprecated
    let keyword: Keyword = Keyword::new(true);
    assert!(keyword.deprecated());
}

#[test]
#[expect(deprecated)]
fn deprecated_struct_field() {
    let sizes: Sizes = Sizes::new(1, 2, Vec::default());
    assert_eq!(sizes.old_width(), 2);
}

#[test]
#[expect(deprecated)]
fn deprecated_element_setter() {
    let mut sizes: Sizes = Sizes::new(1, 2, vec!["a".to_string()]);
    assert_eq!(
        sizes.set_old_names_at(0, "b".to_string()),
        Some("a".to_string())
    );
}

#[test]
#[expect(deprecated)]
fn deprecated_message_field() {
    let label: Label = Label::default().with_old_text(Some("a".to_string()));
    assert_eq!(label.old_text(), Some("a"));
}

#[test]
#[expect(deprecated)]
fn deprecated_ref_getter() {
    let label: Label = Label::default().with_old_text(Some("a".to_string()));
    let encoded: LabelBuf = LabelBuf::try_from(&label).expect("an encoded label");
    assert_eq!(encoded.as_ref().old_text(), Some("a"));
}

#[test]
#[expect(deprecated)]
fn deprecated_buf_setter() {
    let mut encoded: LabelBuf = LabelBuf::try_from(&Label::default()).expect("an encoded label");
    encoded.set_old_text(Some("b")).expect("a set field");
    assert_eq!(encoded.as_ref().old_text(), Some("b"));
}

#[test]
#[expect(deprecated)]
fn deprecated_builder_field() {
    let builder: LabelBuilder<'_> = LabelBuilder {
        old_text: Some("a"),
        ..LabelBuilder::default()
    };
    check_builder!(
        &builder,
        &Label::default().with_old_text(Some("a".to_string()))
    );
}

#[test]
#[expect(deprecated)]
fn deprecated_enum_case() {
    assert_eq!(Level::Medium.tag_number().get(), 2);
}

#[test]
#[expect(deprecated)]
fn deprecated_variant_case() {
    assert_eq!(Amount::OldNumber(2).tag_number().get(), 2);
}

#[test]
#[expect(deprecated)]
fn deprecated_variant_case_without_value() {
    assert!(Amount::Nothing.is_nothing());
}

#[test]
#[expect(deprecated)]
fn deprecated_service() {
    let wrapper: proto_packet_test::deprecated::OldGreeterService<u8> =
        proto_packet_test::deprecated::OldGreeterService::new(1);
    assert_eq!(*wrapper.service(), 1);
}

#[tokio::test]
#[expect(deprecated)]
async fn deprecated_call() {
    let service: PingerService<TestPinger> = PingerService::new(TestPinger);
    assert_eq!(service.service().ping(&(), 1).await.ok(), Some(1));
    assert_eq!(service.service().old_ping(&(), 1).await.ok(), Some(2));
}
