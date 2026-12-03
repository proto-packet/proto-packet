#[macro_use]
mod support;

use proto_packet_test::messages::names::{
    ClearNames, ClearNamesBuf, ClearNamesRef, ClearNamesView, FunctionNames, FunctionNamesBuf,
    FunctionNamesRef, FunctionNamesView,
};

#[test]
fn function_names() {
    // a getter named like a function of a form gets a trailing underscore, so the message is
    // still created through `default`
    let value: FunctionNames = FunctionNames::default()
        .with_default(Some(1))
        .with_new(Some(2))
        .with_validate(Some(3))
        .with_as_bytes(Some(4))
        .with_unknown_fields(Some(5))
        .with_encode_to_vec(Some(6));
    assert_eq!(value.default_(), Some(1));
    assert_eq!(value.new_(), Some(2));
    assert_eq!(value.validate_(), Some(3));
    assert_eq!(value.as_bytes_(), Some(4));
    assert_eq!(value.unknown_fields_(), Some(5));
    assert_eq!(value.encode_to_vec_(), Some(6));
    assert_eq!(value.unknown_fields().iter().len(), 0);

    let bytes: Vec<u8> = check_forms!(
        &value,
        FunctionNames,
        FunctionNamesRef,
        FunctionNamesBuf,
        FunctionNamesView
    );
    assert!(FunctionNamesRef::validate(bytes.as_slice()).is_ok());
    let encoded: FunctionNamesRef<'_> = FunctionNamesRef::new(bytes.as_slice()).unwrap();
    assert_eq!(encoded.as_bytes(), bytes.as_slice());
    assert_eq!(encoded.default_(), Some(1));
    assert_eq!(encoded.new_(), Some(2));
    assert_eq!(encoded.validate_(), Some(3));
    assert_eq!(encoded.as_bytes_(), Some(4));
    assert_eq!(encoded.encode_to_vec_(), Some(6));
    assert_eq!(FunctionNamesView::from(encoded).default_(), Some(1));
}

#[test]
fn clear_names() {
    // a field can be named like the clear function a field doesn't have
    let value: ClearNames = ClearNames::default()
        .with_name(Some(1))
        .with_clear_name(Some(2));
    assert_eq!((value.name(), value.clear_name()), (Some(1), Some(2)));
    check_forms!(
        &value,
        ClearNames,
        ClearNamesRef,
        ClearNamesBuf,
        ClearNamesView
    );
}
