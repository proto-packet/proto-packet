#[macro_use]
mod support;

use proto_packet_test::messages::empty::{Empty, EmptyBuf, EmptyRef, EmptyView};
use proto_packet_test::messages::tags::{
    EdgeTags, EdgeTagsBuf, EdgeTagsRef, EdgeTagsView, UnorderedTags, UnorderedTagsBuf,
    UnorderedTagsRef, UnorderedTagsView,
};
use support::{join, le16, le32};

#[test]
fn forms() {
    let bytes: Vec<u8> = check_forms!(&Empty::default(), Empty, EmptyRef, EmptyBuf, EmptyView);
    assert!(bytes.is_empty());

    for value in [
        EdgeTags::default(),
        EdgeTags::default().with_min(Some(1)),
        EdgeTags::default().with_max(Some(2)),
        EdgeTags::default().with_min(Some(1)).with_max(Some(2)),
    ] {
        check_forms!(&value, EdgeTags, EdgeTagsRef, EdgeTagsBuf, EdgeTagsView);
    }

    let value: UnorderedTags = UnorderedTags::default()
        .with_three(Some("c".to_string()))
        .with_one(Some("a".to_string()));
    check_forms!(
        &value,
        UnorderedTags,
        UnorderedTagsRef,
        UnorderedTagsBuf,
        UnorderedTagsView
    );
}

#[test]
fn bytes() {
    // [count][tags][ends][values], where the ends count from the end list at 6
    assert_eq!(
        encode!(&EdgeTags::default().with_min(Some(1)).with_max(Some(2))),
        join(&[
            &le16(2),
            &le16(1),
            &le16(u16::MAX),
            &le32(8),
            &le32(1),
            &le32(2),
        ])
    );

    // the fields are stored in the order of their tag numbers, & the ends count from the end
    // list at 8
    assert_eq!(
        encode!(
            &UnorderedTags::default()
                .with_three(Some("c".to_string()))
                .with_one(Some("a".to_string()))
                .with_two(Some("bb".to_string()))
        ),
        join(&[
            &le16(3),
            &le16(1),
            &le16(2),
            &le16(3),
            &le32(9),
            &le32(11),
            b"a",
            b"bb",
            b"c",
        ])
    );
}
