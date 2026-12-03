#[macro_use]
mod support;

use proto_packet::io::MapRef;
use proto_packet_test::messages::collections::{
    Collections, CollectionsBuf, CollectionsRef, CollectionsView, Entry, EntryBuf, EntryRef,
    EntryView,
};
use std::collections::{BTreeMap, BTreeSet};
use support::{join, le16, le32};

/// Creates a `String` with the `text`.
fn s(text: &str) -> String {
    text.to_string()
}

/// Creates an `Entry` with the `key` & the `value`.
fn entry(key: &str, value: u32) -> Entry {
    Entry::default()
        .with_key(Some(s(key)))
        .with_value(Some(value))
}

/// The `Collections` with every field present.
fn filled() -> Collections {
    Collections::default()
        .with_one(Some(vec![1, 2]))
        .with_two(Some(vec![s("a"), s("")]))
        .with_three(Some(vec![entry("k", 1), Entry::default()]))
        .with_four(Some([1, 2, 3]))
        .with_five(Some([
            true, false, true, false, true, false, true, false, true, true,
        ]))
        .with_six(Some([s("x"), s("yz")]))
        .with_seven(Some(BTreeMap::from([(s("a"), 1), (s("b"), 2)])))
        .with_eight(Some(BTreeMap::from([
            (entry("k", 1), entry("v", 2)),
            (Entry::default(), Entry::default()),
        ])))
        .with_nine(Some(Box::new([entry("a", 1), Entry::default()])))
        .with_ten(Some(BTreeSet::from([entry("k", 1), Entry::default()])))
}

#[test]
fn forms() {
    let values: Vec<Entry> = vec![
        Entry::default(),
        entry("", 0),
        entry("k", 1),
        Entry::default().with_value(Some(u32::MAX)),
    ];
    for value in values {
        check_forms!(&value, Entry, EntryRef, EntryBuf, EntryView);
    }

    let values: Vec<Collections> = vec![
        Collections::default(),
        filled(),
        // a collection without elements is still present
        Collections::default()
            .with_one(Some(Vec::default()))
            .with_three(Some(Vec::default()))
            .with_seven(Some(BTreeMap::default()))
            .with_eight(Some(BTreeMap::default()))
            .with_ten(Some(BTreeSet::default())),
        Collections::default().with_three(Some(vec![Entry::default(); 3])),
        filled().with_two(None).with_six(None).with_eight(None),
    ];
    for value in values {
        check_forms!(
            &value,
            Collections,
            CollectionsRef,
            CollectionsBuf,
            CollectionsView
        );
    }
}

#[test]
fn bytes() {
    // the count, the tags & the end of an `Entry` with both fields are 10 bytes, & the end
    // counts from the end list at 6
    let entry_bytes: Vec<u8> = join(&[&le16(2), &le16(1), &le16(2), &le32(5), b"k", &le32(1)]);
    assert_eq!(encode!(&entry("k", 1)), entry_bytes);

    let test_cases: Vec<(Collections, Vec<u8>)> = vec![
        // a list without elements is a field with a value of no bytes
        (
            Collections::default().with_one(Some(Vec::default())),
            join(&[&le16(1), &le16(1)]),
        ),
        (
            Collections::default().with_one(Some(vec![1, 2])),
            join(&[&le16(1), &le16(1), &le32(1), &le32(2)]),
        ),
        // a list of messages has its count & an end, since a message is variable-size, & the
        // end counts from the end list
        (
            Collections::default().with_three(Some(vec![entry("k", 1), Entry::default()])),
            join(&[
                &le16(1),
                &le16(3),
                &le32(2),
                &le32(19),
                entry_bytes.as_slice(),
            ]),
        ),
        // an array of `bool` elements is bits
        (
            Collections::default().with_five(Some([true; 10])),
            join(&[&le16(1), &le16(5), &[0xFF, 0b11]]),
        ),
        // an array of variable-size elements has its ends
        (
            Collections::default().with_six(Some([s("x"), s("yz")])),
            join(&[&le16(1), &le16(6), &le32(5), b"x", b"yz"]),
        ),
    ];
    for (value, expected) in test_cases {
        assert_eq!(encode!(&value), expected, "{value:?}");
    }
}

#[test]
fn key_order() {
    // a message is ordered by its encoded bytes, so a `u32` is ordered by its lowest byte
    let ordered: Vec<Entry> = vec![
        Entry::default(),
        Entry::default().with_key(Some(s("b"))),
        Entry::default().with_value(Some(256)),
        Entry::default().with_value(Some(1)),
        entry("a", 0),
    ];
    for pair in ordered.windows(2) {
        let (a, b): (Vec<u8>, Vec<u8>) = (encode!(&pair[0]), encode!(&pair[1]));
        assert!(a < b, "{pair:?}");
        assert!(pair[0] < pair[1], "{pair:?}");
    }
    let mut sorted: Vec<Entry> = ordered.iter().rev().cloned().collect();
    sorted.sort();
    assert_eq!(sorted, ordered);

    // a native map & its encoded map have the keys in the same order
    let map: BTreeMap<Entry, Entry> = ordered
        .iter()
        .map(|key: &Entry| (key.clone(), key.clone()))
        .collect();
    let value: Collections = Collections::default().with_eight(Some(map));
    let bytes: Vec<u8> = check_forms!(
        &value,
        Collections,
        CollectionsRef,
        CollectionsBuf,
        CollectionsView
    );
    let encoded: CollectionsRef<'_> = CollectionsRef::new(bytes.as_slice()).unwrap();
    let eight: MapRef<'_, Entry, Entry> = encoded.eight().unwrap();
    let keys: Vec<Entry> = eight
        .iter()
        .map(|(key, _): (EntryRef<'_>, EntryRef<'_>)| key.decode())
        .collect();
    assert_eq!(keys, ordered);
    for key in &ordered {
        let found: Option<EntryRef<'_>> = eight.get(key);
        assert_eq!(
            found.map(|found: EntryRef<'_>| found.decode()).as_ref(),
            Some(key),
            "{key:?}"
        );
    }
    assert!(eight.get(&entry("missing", 0)).is_none());

    // the keys of an encoded map are strictly increasing by their bytes
    let low: Vec<u8> = encode!(&Entry::default().with_value(Some(256)));
    let high: Vec<u8> = encode!(&Entry::default().with_value(Some(1)));
    let test_cases: &[(&[u8], &[u8], bool)] = &[
        (low.as_slice(), high.as_slice(), true),
        (high.as_slice(), low.as_slice(), false),
        (low.as_slice(), low.as_slice(), false),
    ];
    for (first, second, is_valid) in test_cases {
        // [keys end][keys: count, end, first, second][values: 2 bytes]
        let bytes: Vec<u8> = join(&[&le32(28), &le32(2), &le32(12), first, second, &[0, 0]]);
        assert_eq!(
            MapRef::<Entry, u8>::new(bytes.as_slice()).is_ok(),
            *is_valid,
            "keys: {first:?} {second:?}"
        );
    }
}

#[test]
fn getters() {
    let value: Collections = filled();
    let bytes: Vec<u8> = encode!(&value);
    let encoded: CollectionsRef<'_> = CollectionsRef::new(bytes.as_slice()).unwrap();
    assert_eq!(encoded.one().unwrap().decode(), vec![1, 2]);
    assert_eq!(encoded.two().unwrap().get(1), Some(""));
    assert_eq!(encoded.three().unwrap().get(0).unwrap().key(), Some("k"));
    assert_eq!(encoded.three().unwrap().get(1).unwrap().key(), None);
    assert_eq!(encoded.four().unwrap().decode(), [1, 2, 3]);
    assert_eq!(encoded.five().unwrap().decode(), *value.five().unwrap());
    assert_eq!(encoded.six().unwrap().decode(), [s("x"), s("yz")]);
    assert_eq!(encoded.seven().unwrap().get(&s("b")), Some(2));
    assert_eq!(encoded.seven().unwrap().get_borrowed("b"), Some(2));
    assert_eq!(encoded.seven().unwrap().get_borrowed("c"), None);
    assert_eq!(
        encoded
            .eight()
            .unwrap()
            .get(&entry("k", 1))
            .unwrap()
            .value(),
        Some(2)
    );
    assert_eq!(encoded.nine().unwrap().decode()[0], entry("a", 1));
    assert_eq!(value.nine().unwrap()[0], entry("a", 1));

    for view in [
        CollectionsView::from(&value),
        CollectionsView::from(encoded),
    ] {
        assert_eq!(view.one().unwrap().len(), 2, "{view:?}");
        assert_eq!(view.three().unwrap().len(), 2, "{view:?}");
        assert_eq!(view.seven().unwrap().len(), 2, "{view:?}");
        assert_eq!(view.seven().unwrap().get_borrowed("a"), Some(1), "{view:?}");
        assert_eq!(view.seven().unwrap().get_borrowed("c"), None, "{view:?}");
        assert_eq!(view.eight().unwrap().len(), 2, "{view:?}");
        assert!(view.ten().unwrap().contains(&entry("k", 1)), "{view:?}");
    }
}

#[test]
fn setters() {
    let value: Collections = filled();
    let mut buf: CollectionsBuf = CollectionsBuf::try_from(&Collections::default()).unwrap();
    buf.set_ten(value.ten().unwrap()).unwrap();
    buf.set_nine(value.nine()).unwrap();
    buf.set_eight(value.eight().unwrap()).unwrap();
    buf.set_seven(value.seven().unwrap()).unwrap();
    buf.set_six(value.six()).unwrap();
    buf.set_five(value.five()).unwrap();
    buf.set_four(value.four()).unwrap();
    buf.set_three(value.three().unwrap()).unwrap();
    buf.set_two(value.two().unwrap()).unwrap();
    buf.set_one(value.one().unwrap()).unwrap();
    assert_eq!(buf.as_bytes(), encode!(&value));

    buf.set_one(&Vec::<u32>::default()).unwrap();
    buf.clear_three();
    buf.set_two(&[s("a longer text")][..]).unwrap();
    assert_eq!(
        buf.decode(),
        filled()
            .with_one(Some(Vec::default()))
            .with_two(Some(vec![s("a longer text")]))
            .with_three(None)
    );
}

#[test]
fn order() {
    // the order of a message is the order of its bytes, which are compared without writing them
    let values: Vec<Collections> = vec![
        Collections::default(),
        Collections::default().with_one(Some(Vec::default())),
        filled(),
        filled().with_one(Some(vec![1])),
        filled().with_one(Some(vec![1, 2, 3])),
        filled().with_one(Some(vec![256, 2])),
        filled().with_two(Some(vec![s("a")])),
        filled().with_two(Some(vec![s("ab"), s("")])),
        filled().with_two(Some(vec![s("a"), s("x")])),
        filled().with_three(Some(vec![Entry::default()])),
        filled().with_three(Some(vec![entry("k", 2), Entry::default()])),
        filled().with_four(Some([1, 2, 4])),
        filled().with_six(Some([s("x"), s("y")])),
        filled().with_six(Some([s("xy"), s("")])),
        filled().with_seven(Some(BTreeMap::from([(s("a"), 2)]))),
        filled().with_nine(None),
    ];
    for a in &values {
        for b in &values {
            assert_eq!(a.cmp(b), encode!(a).cmp(&encode!(b)), "{a:?} {b:?}");
        }
    }
}

#[test]
fn source_setters() {
    // a field is set from any source of its value, like borrowed text, without a native value
    let mut buf: CollectionsBuf = CollectionsBuf::try_from(&Collections::default()).unwrap();
    buf.set_two(&["a", "bc"][..]).unwrap();
    let names: BTreeMap<&str, u32> = BTreeMap::from([("k", 5)]);
    buf.set_seven(&names).unwrap();
    let expected: Collections = Collections::default()
        .with_two(Some(vec![s("a"), s("bc")]))
        .with_seven(Some(BTreeMap::from([(s("k"), 5)])));
    assert_eq!(buf, expected);

    // a field that is cleared is absent
    buf.clear_two();
    assert_eq!(buf, expected.with_two(None));
}
