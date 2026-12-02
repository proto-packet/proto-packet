#[macro_use]
mod support;

use proto_packet_test::variants::empty_cases::{
    Signal, SignalBuf, SignalRef, SignalView, Value, ValueBuf, ValueBuilder, ValueRef,
    ValueRefCase, ValueView, ValueViewCase,
};
use std::cmp::Ordering;
use support::{join, le16, le32};

#[test]
fn forms() {
    for value in [Value::None, Value::Number(5), Value::Unknown] {
        check_forms!(&value, Value, ValueRef, ValueBuf, ValueView);
    }
    for value in [Signal::Start, Signal::Stop] {
        check_forms!(&value, Signal, SignalRef, SignalBuf, SignalView);
    }

    // [tag], with no value
    assert_eq!(encode!(&Value::None), le16(1));
    assert_eq!(encode!(&Value::Number(5)), join(&[&le16(2), &le32(5)]));
    assert_eq!(encode!(&Signal::Stop), le16(2));
}

#[test]
fn validation() {
    // a case without a value has no bytes
    let test_cases: Vec<(Vec<u8>, bool)> = vec![
        (le16(1).to_vec(), true),
        (join(&[&le16(1), &[0]]), false),
        (join(&[&le16(3), &[1, 2]]), false),
        // a case the variant doesn't have keeps its bytes
        (join(&[&le16(4), &[1, 2]]), true),
    ];
    for (bytes, is_valid) in test_cases {
        assert_eq!(
            ValueRef::new(bytes.as_slice()).is_ok(),
            is_valid,
            "bytes: {bytes:?}"
        );
        assert_eq!(
            Value::decode_from_slice(bytes.as_slice()).is_ok(),
            is_valid,
            "bytes: {bytes:?}"
        );
    }
}

#[test]
fn checks() {
    // a case without a value has a check, in every form
    for value in [Value::None, Value::Number(5), Value::Unknown] {
        let bytes: Vec<u8> = encode!(&value);
        let encoded: ValueRef<'_> = ValueRef::new(bytes.as_slice()).unwrap();
        let is_none: bool = value == Value::None;
        let is_unknown: bool = value == Value::Unknown;
        assert_eq!(value.is_none(), is_none, "{value:?}");
        assert_eq!(encoded.is_none(), is_none, "{value:?}");
        assert_eq!(value.is_unknown(), is_unknown, "{value:?}");
        assert_eq!(encoded.is_unknown(), is_unknown, "{value:?}");
        for view in [ValueView::from(&value), ValueView::from(encoded)] {
            assert_eq!(view.is_none(), is_none, "{value:?}");
            assert_eq!(view.is_unknown(), is_unknown, "{value:?}");
            assert_eq!(view.as_number(), value.as_number(), "{value:?}");
        }
    }
    assert_eq!(Value::Unknown.tag_number().get(), 3);
}

#[test]
fn cases() {
    // the case of a ref & of a view can be matched on
    for value in [Value::None, Value::Number(5), Value::Unknown] {
        let bytes: Vec<u8> = encode!(&value);
        let encoded: ValueRef<'_> = ValueRef::new(bytes.as_slice()).unwrap();
        let from_ref: Option<Value> = match encoded.case() {
            ValueRefCase::None => Some(Value::None),
            ValueRefCase::Number(number) => Some(Value::Number(number)),
            ValueRefCase::Unknown => Some(Value::Unknown),
            ValueRefCase::Unrecognized { .. } => None,
        };
        assert_eq!(from_ref.as_ref(), Some(&value));
        for view in [ValueView::from(&value), ValueView::from(encoded)] {
            let from_view: Option<Value> = match view.case() {
                ValueViewCase::None => Some(Value::None),
                ValueViewCase::Number(number) => Some(Value::Number(number)),
                ValueViewCase::Unknown => Some(Value::Unknown),
                ValueViewCase::Unrecognized { .. } => None,
            };
            assert_eq!(from_view.as_ref(), Some(&value), "{view:?}");
        }
    }

    // a case without a value that the reader doesn't know is unrecognized, with no bytes
    let value: Signal = Signal::decode_from_slice(&encode!(&Value::Unknown)).unwrap();
    let Signal::Unrecognized(case) = &value else {
        panic!("expected an unrecognized case: {value:?}");
    };
    assert_eq!((case.tag_number().get(), case.value()), (3, [].as_slice()));
    assert_eq!(encode!(&value), le16(3));
}

#[test]
fn buf_setters() {
    // a setter of a case without a value writes only its tag
    let mut buf: ValueBuf = ValueBuf::try_from(&Value::Number(5)).unwrap();
    buf.set_none();
    assert_eq!(buf.decode(), Value::None);
    buf.set_number(7).unwrap();
    assert_eq!(buf.decode(), Value::Number(7));
    buf.set_unknown();
    assert_eq!(buf.as_bytes(), le16(3));
    assert_eq!(buf.decode(), Value::Unknown);
}

#[test]
fn builders() {
    for (builder, value) in [
        (ValueBuilder::None, Value::None),
        (ValueBuilder::Number(5), Value::Number(5)),
        (ValueBuilder::Unknown, Value::Unknown),
    ] {
        assert_eq!(encode!(&builder), encode!(&value), "{value:?}");
    }
}

#[test]
fn order() {
    // the order of a variant is the order of its bytes, & a case without a value has no bytes
    let values: Vec<Value> = vec![
        Value::None,
        Value::Number(1),
        Value::Number(256),
        Value::Unknown,
    ];
    for a in &values {
        for b in &values {
            assert_eq!(a.cmp(b), encode!(a).cmp(&encode!(b)), "{a:?} {b:?}");
        }
    }
    assert_eq!(Value::None.cmp(&Value::None), Ordering::Equal);
}
