#[macro_use]
mod support;

use proto_packet_test::variants::names::{
    EmptyFormNames, EmptyFormNamesBuf, EmptyFormNamesRef, EmptyFormNamesView, FunctionNames,
    FunctionNamesBuf, FunctionNamesRef, FunctionNamesView,
};

#[test]
fn function_names() {
    // a case getter named like a function of a form gets a trailing underscore, and a case can be
    // named like a form
    let test_cases: [(FunctionNames, [Option<u8>; 4]); 4] = [
        (FunctionNames::Bytes(1), [Some(1), None, None, None]),
        (FunctionNames::Ref(2), [None, Some(2), None, None]),
        (FunctionNames::Variant(3), [None, None, Some(3), None]),
        (FunctionNames::View(4), [None, None, None, Some(4)]),
    ];
    for (value, getters) in test_cases {
        assert_eq!(
            [
                value.as_bytes_(),
                value.as_ref_(),
                value.as_variant_(),
                value.as_view_()
            ],
            getters,
            "{value:?}"
        );

        let bytes: Vec<u8> = check_forms!(
            &value,
            FunctionNames,
            FunctionNamesRef,
            FunctionNamesBuf,
            FunctionNamesView
        );
        let encoded: FunctionNamesRef<'_> = FunctionNamesRef::new(bytes.as_slice()).unwrap();
        assert_eq!(encoded.as_bytes(), bytes.as_slice(), "{value:?}");
        assert_eq!(
            [
                encoded.as_bytes_(),
                encoded.as_ref_(),
                encoded.as_variant_(),
                encoded.as_view_()
            ],
            getters,
            "{value:?}"
        );
        let buf: FunctionNamesBuf = FunctionNamesBuf::new(bytes.clone()).unwrap();
        assert_eq!(buf.as_ref().as_bytes_(), getters[0], "{value:?}");
    }
}

#[test]
fn empty_form_names() {
    // a case without a value can be named like a form too
    for value in [EmptyFormNames::Ref, EmptyFormNames::View] {
        check_forms!(
            &value,
            EmptyFormNames,
            EmptyFormNamesRef,
            EmptyFormNamesBuf,
            EmptyFormNamesView
        );
    }
}
