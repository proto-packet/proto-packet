#[macro_use]
mod support;

use proto_packet::Error;
use proto_packet::build::Set;
use proto_packet::io::{SetRef, SetView, encode_to_vec};
use proto_packet_test::structs::empty::Empty;
use proto_packet_test::structs::nested::Point;
use proto_packet_test::structs::sets::{
    SetFields, SetFieldsBuf, SetFieldsBuilder, SetFieldsRef, SetFieldsView,
};
use std::collections::BTreeSet;
use support::{join, le32, uuid};

/// Creates a `String` from the `text`.
fn s(text: &str) -> String {
    text.to_string()
}

/// The `SetFields` with every set empty.
fn empty() -> SetFields {
    SetFields::new(
        BTreeSet::default(),
        BTreeSet::default(),
        BTreeSet::default(),
        BTreeSet::default(),
        BTreeSet::default(),
        None,
        BTreeSet::default(),
        BTreeSet::default(),
    )
}

/// The `SetFields` with elements in every set.
fn filled() -> SetFields {
    SetFields::new(
        BTreeSet::from([1, 256, 7]),
        BTreeSet::from([s("bc"), s("a"), s("")]),
        BTreeSet::from([Point::new(1, 2), Point::new(0, 9)]),
        BTreeSet::from([vec![1, 0], vec![], vec![1]]),
        BTreeSet::from([BTreeSet::default(), BTreeSet::from([3, 1])]),
        Some(BTreeSet::from([uuid()])),
        BTreeSet::from([Empty::new()]),
        BTreeSet::from([true, false]),
    )
}

#[test]
fn forms() {
    let values: Vec<SetFields> = vec![
        empty(),
        filled(),
        empty().with_six(Some(BTreeSet::default())),
        filled()
            .with_one((0..100).collect())
            .with_two(BTreeSet::from([s("a long text")]))
            .with_six(None),
    ];
    for value in values {
        check_forms!(&value, SetFields, SetFieldsRef, SetFieldsBuf, SetFieldsView);
    }
}

#[test]
fn elements() {
    // a set is the list of its elements, in their order
    let encoded: Vec<u8> = encode_to_vec(&BTreeSet::from([3u32, 1, 2])).unwrap();
    assert_eq!(encoded, join(&[&le32(1), &le32(2), &le32(3)]));
    let encoded: Vec<u8> = encode_to_vec(&BTreeSet::from([s("bc"), s("a")])).unwrap();
    assert_eq!(encoded, join(&[&le32(2), &le32(5), b"a", b"bc"]));
    assert!(
        encode_to_vec(&BTreeSet::<u8>::default())
            .unwrap()
            .is_empty()
    );
}

#[test]
fn validation() {
    // the elements are strictly increasing
    type TestCase<'a> = (&'a [u8], Result<&'a [u8], Error>);
    let test_cases: &[TestCase<'_>] = &[
        (&[], Ok(&[])),
        (&[1], Ok(&[1])),
        (&[1, 2, 9], Ok(&[1, 2, 9])),
        (&[2, 1], Err(Error::InvalidSet)),
        (&[1, 1], Err(Error::InvalidSet)),
    ];
    for (bytes, expected) in test_cases {
        let decoded: Result<BTreeSet<u8>, Error> =
            SetRef::<u8>::new(bytes).map(|set: SetRef<'_, u8>| set.decode());
        let expected: Result<BTreeSet<u8>, Error> =
            expected.map(|elements: &[u8]| elements.iter().copied().collect());
        assert_eq!(decoded, expected, "bytes: {bytes:?}");
    }

    // variable-size elements are in the order of their bytes
    let ordered: Vec<u8> = join(&[&le32(2), &le32(5), b"a", b"bc"]);
    assert!(SetRef::<String>::new(&ordered).is_ok());
    let unordered: Vec<u8> = join(&[&le32(2), &le32(6), b"bc", b"a"]);
    assert_eq!(SetRef::<String>::new(&unordered), Err(Error::InvalidSet));
}

#[test]
fn getters() {
    let value: SetFields = filled();
    let bytes: Vec<u8> = encode!(&value);
    let encoded: SetFieldsRef<'_> = SetFieldsRef::new(bytes.as_slice()).unwrap();

    assert!(encoded.one().contains(&256));
    assert!(!encoded.one().contains(&2));
    assert_eq!(encoded.one().iter().collect::<Vec<u32>>(), [1, 7, 256]);
    assert!(encoded.two().contains(&s("bc")));
    assert!(encoded.two().contains_borrowed("a"));
    assert!(!encoded.two().contains_borrowed("b"));
    assert!(encoded.three().contains(&Point::new(0, 9)));
    assert!(encoded.four().contains(&vec![]));
    assert!(encoded.five().contains(&BTreeSet::from([1, 3])));
    assert!(encoded.six().unwrap().contains(&uuid()));
    assert_eq!(encoded.seven().len(), 1);
    assert_eq!(encoded.eight().iter().collect::<Vec<bool>>(), [false, true]);

    let views: [SetFieldsView<'_>; 2] = [SetFieldsView::from(&value), SetFieldsView::from(encoded)];
    for view in views {
        assert!(view.one().contains(&7));
        assert!(view.two().contains_borrowed(""));
        assert_eq!(view.two().len(), 3);
        assert!(
            view.six()
                .is_some_and(|six: SetView<'_, _>| !six.is_empty())
        );
        assert_eq!(view.five().iter().map(|set| set.len()).sum::<usize>(), 2);
    }
}

#[test]
fn element_setters() {
    // a native set adds & removes in place, & an absent set gets its first element
    let mut value: SetFields = empty();
    assert!(value.add_one_element(5));
    assert!(!value.add_one_element(5));
    assert!(value.add_six_element(uuid()));
    assert_eq!(value.six(), Some(&BTreeSet::from([uuid()])));
    assert!(value.remove_one_element(&5));
    assert!(!value.remove_one_element(&5));
    assert!(!empty().remove_six_element(&uuid()));

    // a buf writes the set again when it changes
    let mut buf: SetFieldsBuf = SetFieldsBuf::try_from(&filled()).unwrap();
    let mut expected: SetFields = filled();
    assert!(buf.add_two_element("b").unwrap());
    assert!(!buf.add_two_element("b").unwrap());
    expected.add_two_element(s("b"));
    assert!(buf.add_two_element("c").unwrap());
    assert!(buf.remove_two_element("c").unwrap());
    assert!(!buf.remove_two_element("c").unwrap());
    assert!(buf.remove_one_element(&7).unwrap());
    assert!(!buf.remove_one_element(&7).unwrap());
    expected.remove_one_element(&7);
    assert!(buf.add_five_element(&BTreeSet::from([2])).unwrap());
    expected.add_five_element(BTreeSet::from([2]));
    assert!(buf.remove_seven_element(&Empty::new()).unwrap());
    expected.remove_seven_element(&Empty::new());
    assert_eq!(buf.decode(), expected);
    assert_eq!(buf.as_bytes(), encode!(&expected));

    // an absent set of a buf gets its first element
    let mut buf: SetFieldsBuf = SetFieldsBuf::try_from(&empty()).unwrap();
    assert!(!buf.remove_six_element(&uuid()).unwrap());
    assert!(buf.add_six_element(&uuid()).unwrap());
    assert_eq!(buf.decode().six(), Some(&BTreeSet::from([uuid()])));
}

#[test]
fn builders() {
    // a builder writes a slice or a mapped set in order, & a borrowed set as it is
    let value: SetFields = filled();
    let two: Vec<String> = vec![s(""), s("a"), s("bc")];
    let seven: [Empty; 1] = [Empty::new()];
    let builder: SetFieldsBuilder<'_> = SetFieldsBuilder {
        one: (&[1, 7, 256]).into(),
        two: unsafe { Set::mapped(value.two(), |text: &String| text.as_str()) },
        three: value.three().into(),
        four: value.four().into(),
        five: value.five().into(),
        six: value.six().map(Set::from),
        seven: (&seven).into(),
        eight: (&[false, true]).into(),
    };
    assert_eq!(encode!(&builder), encode!(&value));
    let two: Vec<&str> = two.iter().map(String::as_str).collect();
    let builder: SetFieldsBuilder<'_> = SetFieldsBuilder {
        two: two.as_slice().into(),
        ..builder
    };
    assert_eq!(encode!(&builder), encode!(&value));

    // elements that aren't each before the next are an error
    for one in [&[7, 1][..], &[1, 1]] {
        let builder: SetFieldsBuilder<'_> = SetFieldsBuilder {
            one: one.into(),
            ..builder
        };
        assert_eq!(
            builder.encode_to_vec(),
            Err(Error::InvalidSet),
            "one: {one:?}"
        );
    }
}
