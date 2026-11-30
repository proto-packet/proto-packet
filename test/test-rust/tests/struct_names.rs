#[macro_use]
mod support;

use proto_packet_test::structs::names::{
    FunctionNames, FunctionNamesBuf, FunctionNamesRef, FunctionNamesView, KeywordNames,
    KeywordNamesBuf, KeywordNamesRef, KeywordNamesView,
};

#[test]
fn function_names() {
    // a getter named like a function of a form gets a trailing underscore
    let value: FunctionNames = FunctionNames::new(1, 2, 3);
    assert_eq!(value.new_(), 1);
    assert_eq!(value.decode_(), 2);
    assert_eq!(value.as_bytes_(), 3);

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
    assert_eq!(FunctionNamesView::from(encoded).new_(), 1);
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
