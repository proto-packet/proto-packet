#[macro_use]
mod support;

use proto_packet_test::structs::names::{
    ClearNames, ClearNamesBuf, ClearNamesRef, ClearNamesView, FunctionNames, FunctionNamesBuf,
    FunctionNamesRef, FunctionNamesView, KeywordNames, KeywordNamesBuf, KeywordNamesRef,
    KeywordNamesView,
};

#[test]
fn function_names() {
    // a getter named like a function of a form gets a trailing underscore
    let value: FunctionNames = FunctionNames::new(1, 2, 3, 4, 5);
    assert_eq!(value.new_(), 1);
    assert_eq!(value.decode_(), 2);
    assert_eq!(value.as_bytes_(), 3);

    // a getter named like a trait function that takes the value gets one too
    assert_eq!(value.min_(), 4);
    assert_eq!(value.into_(), 5);

    let bytes: Vec<u8> = check_forms!(
        &value,
        FunctionNames,
        FunctionNamesRef,
        FunctionNamesBuf,
        FunctionNamesView
    );
    let encoded: FunctionNamesRef<'_> = FunctionNamesRef::new(bytes.as_slice()).unwrap();
    assert_eq!(encoded.as_bytes(), bytes.as_slice());
    assert_eq!(encoded.as_bytes_(), 3);
    assert_eq!(encoded.decode(), value);
    assert_eq!(encoded.decode_(), 2);
    assert_eq!(encoded.min_(), 4);
    assert_eq!(encoded.into_(), 5);
    assert_eq!(FunctionNamesView::from(encoded).new_(), 1);
    assert_eq!(FunctionNamesView::from(encoded).min_(), 4);
}

#[test]
fn keyword_names() {
    // a field can be named like the keyword of an option
    let value: KeywordNames = KeywordNames::new(7);
    assert_eq!(value.option(), 7);
    check_forms!(
        &value,
        KeywordNames,
        KeywordNamesRef,
        KeywordNamesBuf,
        KeywordNamesView
    );
}

#[test]
fn clear_names() {
    // a field can be named like the clear function a field doesn't have
    let value: ClearNames = ClearNames::new(1, 2);
    assert_eq!((value.name(), value.clear_name()), (1, 2));
    check_forms!(
        &value,
        ClearNames,
        ClearNamesRef,
        ClearNamesBuf,
        ClearNamesView
    );

    // each field is set by its own setter
    let mut buf: ClearNamesBuf = ClearNamesBuf::from(&value);
    buf.set_name(3);
    buf.set_clear_name(4);
    assert_eq!(buf.decode(), ClearNames::new(3, 4));
}
