#[macro_use]
mod support;

use proto_packet::message::FieldRef;
use proto_packet::types::Float32;
use proto_packet_test::messages::empty::{Empty, EmptyRef};
use proto_packet_test::messages::versions::{
    VersionOne, VersionOneBuf, VersionOneRef, VersionOneView, VersionTwo, VersionTwoBuf,
    VersionTwoRef, VersionTwoView,
};
use support::{bits, join, le16, le32};

/// The `VersionTwo` with every field present.
fn two() -> VersionTwo {
    VersionTwo::default()
        .with_is_new(Some(true))
        .with_id(Some(7))
        .with_score(Some(Float32::new(1.5)))
        .with_name(Some("n".to_string()))
        .with_notes(Some(vec!["x".to_string()]))
}

/// The `VersionOne` with the fields of the `VersionTwo` it has, and no others.
fn one() -> VersionOne {
    VersionOne::default()
        .with_id(Some(7))
        .with_name(Some("n".to_string()))
}

#[test]
fn unknown_fields() {
    // a message keeps the fields it doesn't have, and writes them back unchanged
    let bytes: Vec<u8> = encode!(&two());
    let decoded: VersionOne = VersionOne::decode_from_slice(bytes.as_slice()).unwrap();
    assert_eq!(decoded.id(), Some(7));
    assert_eq!(decoded.name(), Some("n"));
    assert_eq!(encode!(&decoded), bytes);
    let unknown: Vec<(u16, Vec<u8>)> = decoded
        .unknown_fields()
        .iter()
        .map(|field: FieldRef<'_>| (field.tag(), field.value().to_vec()))
        .collect();
    let expected: Vec<(u16, Vec<u8>)> = VersionTwoRef::new(bytes.as_slice())
        .unwrap()
        .as_message()
        .iter()
        .filter(|field: &FieldRef<'_>| [1, 3, 5].contains(&field.tag()))
        .map(|field: FieldRef<'_>| (field.tag(), field.value().to_vec()))
        .collect();
    assert_eq!(expected.len(), 3);
    assert_eq!(unknown, expected);
    assert_eq!(one().unknown_fields().iter().len(), 0);
    check_forms!(
        &two(),
        VersionTwo,
        VersionTwoRef,
        VersionTwoBuf,
        VersionTwoView
    );
    check_forms!(
        &decoded,
        VersionOne,
        VersionOneRef,
        VersionOneBuf,
        VersionOneView
    );

    // the fields it doesn't have are part of its value
    let encoded: VersionOneRef<'_> = VersionOneRef::new(bytes.as_slice()).unwrap();
    assert_eq!(encoded.as_message().len(), 5);
    assert_eq!(decoded, encoded);
    assert_ne!(one(), encoded);
    assert_ne!(one(), decoded);
    let renamed: VersionOne = decoded.clone().with_name(None);
    assert_ne!(renamed, decoded);
    assert_eq!(renamed.unknown_fields().iter().len(), 3);

    // a field it has is changed, and the others are kept
    let changed: Vec<u8> = encode!(&decoded.with_name(Some("changed".to_string())).with_id(None));
    assert_eq!(
        VersionTwo::decode_from_slice(changed.as_slice()).unwrap(),
        two().with_name(Some("changed".to_string())).with_id(None)
    );
}

#[test]
fn unknown_fields_without_known_fields() {
    // a message without fields keeps every field, and writes them back unchanged
    let bytes: Vec<u8> = encode!(&two());
    let decoded: Empty = Empty::decode_from_slice(bytes.as_slice()).unwrap();
    assert_eq!(encode!(&decoded), bytes);
    assert_eq!(EmptyRef::new(bytes.as_slice()).unwrap().as_bytes(), bytes);
}

#[test]
fn unknown_fields_in_place() {
    // a buf sets a field between the fields it doesn't have
    let bytes: Vec<u8> = encode!(&two());
    let mut buf: VersionOneBuf = VersionOneBuf::new(bytes).unwrap();
    buf.set_id(Some(9)).unwrap();
    assert_eq!(
        VersionTwo::decode_from_slice(buf.as_bytes()).unwrap(),
        two().with_id(Some(9))
    );
    buf.set_name(None).unwrap();
    assert_eq!(
        VersionTwo::decode_from_slice(buf.as_bytes()).unwrap(),
        two().with_id(Some(9)).with_name(None)
    );
    buf.set_id(None).unwrap();
    buf.set_name(Some("back")).unwrap();
    assert_eq!(
        VersionTwo::decode_from_slice(buf.as_bytes()).unwrap(),
        two().with_id(None).with_name(Some("back".to_string()))
    );

    // a buf adds a field to a message with only fields it doesn't have
    let bytes: Vec<u8> = encode!(
        &VersionTwo::default()
            .with_is_new(Some(false))
            .with_notes(Some(Vec::default()))
    );
    let mut buf: VersionOneBuf = VersionOneBuf::new(bytes).unwrap();
    assert_eq!(buf.as_ref().id(), None);
    buf.set_id(Some(1)).unwrap();
    assert_eq!(
        VersionTwo::decode_from_slice(buf.as_bytes()).unwrap(),
        VersionTwo::default()
            .with_is_new(Some(false))
            .with_id(Some(1))
            .with_notes(Some(Vec::default()))
    );
}

#[test]
fn unknown_fields_validation() {
    // a field a message doesn't have isn't checked, since its type isn't known
    // [high count: 0][bits: 2, 3][ends: 1][id: u32][score: 1 byte]
    let bytes: Vec<u8> = join(&[&le16(0), &bits(&[2, 3]), &le32(8), &le32(7), &[0xFF]]);
    assert!(VersionOneRef::new(bytes.as_slice()).is_ok());
    assert!(VersionTwoRef::new(bytes.as_slice()).is_err());

    // the fields it has are still checked
    let bytes: Vec<u8> = join(&[&le16(0), &bits(&[2, 3]), &le32(7), &[7, 0, 0], &[0xFF]]);
    assert!(VersionOneRef::new(bytes.as_slice()).is_err());
}

#[test]
fn order() {
    // the order of a message is the order of its bytes, with the fields it doesn't have
    let values: Vec<VersionTwo> = vec![
        VersionTwo::default(),
        two(),
        two().with_is_new(Some(false)),
        two().with_score(None),
        VersionTwo::default().with_notes(Some(vec!["a".to_string(), "b".to_string()])),
    ];
    for a in &values {
        for b in &values {
            let (a_bytes, b_bytes): (Vec<u8>, Vec<u8>) = (encode!(&a), encode!(&b));
            let (a_one, b_one): (VersionOne, VersionOne) = (
                VersionOne::decode_from_slice(a_bytes.as_slice()).unwrap(),
                VersionOne::decode_from_slice(b_bytes.as_slice()).unwrap(),
            );
            assert_eq!(a.cmp(b), a_bytes.cmp(&b_bytes), "{a:?} {b:?}");
            assert_eq!(a_one.cmp(&b_one), a_bytes.cmp(&b_bytes), "{a:?} {b:?}");
        }
    }
}
