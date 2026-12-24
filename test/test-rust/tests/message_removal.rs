#[macro_use]
mod support;

use proto_packet::message::FieldRef;
use proto_packet_test::messages::empty::{Empty, EmptyBuf};
use proto_packet_test::messages::nested::{NamedFields, NamedFieldsBuf};
use proto_packet_test::messages::tags::{EdgeTags, EdgeTagsBuf};
use proto_packet_test::messages::versions::{VersionOne, VersionOneBuf};
use support::message;

/// The fields that the messages are made of, as tag numbers in order with their values.
///
/// # Note
/// - The tags are on both sides of 64, which is the last one that is a bit.
/// - Each type has some of the fields, and the values of the others can be any bytes.
const FIELDS: [(u16, &[u8]); 5] = [
    (1, &[1, 0, 0, 0]),
    (2, &[2, 0, 0, 0]),
    (64, &[]),
    (65, &[1, 2, 3]),
    (u16::MAX, &[4, 0, 0, 0]),
];

/// The tag numbers that no message has.
const ABSENT_TAGS: [u16; 4] = [0, 4, 63, 66];

/// Checks the functions that remove fields, on each message that has some of the fields.
///
/// # Note
/// - The type has the fields with the `known_tags`.
macro_rules! check_removal {
    ($native:ty, $buf:ty, $known_tags:expr) => {{
        let known_tags: &[u16] = $known_tags;
        let tags = FIELDS.iter().map(|(tag, _): &(u16, &[u8])| *tag);
        for present in 0..1 << FIELDS.len() {
            let fields: Vec<(u16, &[u8])> = (0..FIELDS.len())
                .filter(|index: &usize| present & (1 << index) != 0)
                .map(|index: usize| FIELDS[index])
                .collect();
            let bytes: Vec<u8> = message(fields.as_slice());
            let native: $native = <$native>::decode_from_slice(bytes.as_slice()).unwrap();
            let buf: $buf = <$buf>::new(bytes).unwrap();

            for tag in tags.clone().chain(ABSENT_TAGS) {
                let removed: Option<(u16, &[u8])> = fields
                    .iter()
                    .copied()
                    .find(|(t, _): &(u16, &[u8])| *t == tag);
                let unknown: Option<(u16, &[u8])> = native
                    .unknown_fields()
                    .get(tag)
                    .map(|field: FieldRef<'_>| (field.tag(), field.value()));
                let expected: Option<(u16, &[u8])> =
                    removed.filter(|_: &(u16, &[u8])| !known_tags.contains(&tag));
                assert_eq!(unknown, expected, "fields: {fields:?}, tag: {tag}");

                let mut left: Vec<(u16, &[u8])> = fields.clone();
                left.retain(|(t, _): &(u16, &[u8])| *t != tag);
                let expected: Vec<u8> = message(left.as_slice());
                let (mut native, mut buf): ($native, $buf) = (native.clone(), buf.clone());
                let is_present: bool = removed.is_some();
                assert_eq!(native.remove_field(tag), is_present, "{fields:?}, {tag}");
                assert_eq!(buf.remove_field(tag), is_present, "{fields:?}, {tag}");
                assert_eq!(encode!(&native), expected, "fields: {fields:?}, tag: {tag}");
                assert_eq!(buf.as_bytes(), expected, "fields: {fields:?}, tag: {tag}");
            }

            let mut known: Vec<(u16, &[u8])> = fields.clone();
            known.retain(|(tag, _): &(u16, &[u8])| known_tags.contains(tag));
            let expected: Vec<u8> = message(known.as_slice());
            let (mut native, mut buf): ($native, $buf) = (native, buf);
            native.remove_unknown_fields();
            buf.remove_unknown_fields();
            assert!(native.unknown_fields().is_empty(), "fields: {fields:?}");
            assert_eq!(encode!(&native), expected, "fields: {fields:?}");
            assert_eq!(buf.as_bytes(), expected, "fields: {fields:?}");
        }
    }};
}

#[test]
fn some_known_fields() {
    check_removal!(VersionOne, VersionOneBuf, &[2, 4]);
}

#[test]
fn high_known_fields() {
    check_removal!(EdgeTags, EdgeTagsBuf, &[1, u16::MAX]);
}

#[test]
fn no_known_fields() {
    check_removal!(Empty, EmptyBuf, &[]);
}

#[test]
fn nested_messages() {
    // a message in a field keeps the fields it doesn't know
    let label: Vec<u8> = message(&[(1, b"text"), (2, b"unknown")]);
    let bytes: Vec<u8> = message(&[(3, &label), (6, b"unknown")]);
    let expected: Vec<u8> = message(&[(3, &label)]);

    let mut native: NamedFields = NamedFields::decode_from_slice(bytes.as_slice()).unwrap();
    native.remove_unknown_fields();
    assert_eq!(encode!(&native), expected);
    assert_eq!(native.three().unwrap().unknown_fields().len(), 1);

    let mut buf: NamedFieldsBuf = NamedFieldsBuf::new(bytes).unwrap();
    buf.remove_unknown_fields();
    assert_eq!(buf.as_bytes(), expected);
}
