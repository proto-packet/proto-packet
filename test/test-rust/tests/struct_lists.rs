#[macro_use]
mod support;

use proto_packet::io::{ArrayRef, Element, ListRef, ListView};
use proto_packet::support::write_value_unchecked;
use proto_packet_test::structs::empty::Empty;
use proto_packet_test::structs::lists::{
    ListFields, ListFieldsBuf, ListFieldsRef, ListFieldsView, Tree, TreeBuf, TreeRef, TreeView,
};
use proto_packet_test::structs::nested::Point;
use proto_packet_test::structs::types::SpecialTypes;
use std::cmp::Ordering;
use support::{UUID_BYTES, join, le32, s, uuid};

/// The `ListFields` with every list empty.
fn empty() -> ListFields {
    ListFields::new(
        Vec::default(),
        Vec::default(),
        Vec::default(),
        Vec::default(),
        Vec::default(),
        Vec::default(),
        None,
        Vec::default(),
    )
}

/// The `ListFields` with elements in every list.
fn filled() -> ListFields {
    ListFields::new(
        vec![1, 2],
        vec![true, false],
        vec![s("a"), s("")],
        vec![Point::new(1, 2)],
        vec![SpecialTypes::new(uuid(), s("x"))],
        vec![vec![1, 2], vec![]],
        Some(vec![5]),
        vec![Empty::new(), Empty::new()],
    )
}

#[test]
fn forms() {
    let values: Vec<ListFields> = vec![
        empty(),
        filled(),
        empty().with_seven(Some(Vec::default())),
        filled()
            .with_three(vec![s(""), s(""), s("")])
            .with_six(vec![vec![], vec![], vec![9; 5]])
            .with_seven(None)
            .with_eight(vec![Empty::new(); 5]),
        empty()
            .with_one(vec![u32::MAX; 4])
            .with_five(vec![
                SpecialTypes::new(uuid(), s("")),
                SpecialTypes::new(uuid(), s("long text")),
            ])
            .with_eight(vec![Empty::new()]),
    ];
    for value in values {
        check_forms!(
            &value,
            ListFields,
            ListFieldsRef,
            ListFieldsBuf,
            ListFieldsView
        );
    }

    let trees: Vec<Tree> = vec![
        Tree::new(1, Vec::default()),
        Tree::new(1, vec![Tree::new(2, Vec::default())]),
        Tree::new(
            1,
            vec![
                Tree::new(2, Vec::default()),
                Tree::new(3, vec![Tree::new(4, Vec::default()); 3]),
                Tree::new(5, Vec::default()),
            ],
        ),
    ];
    for value in trees {
        check_forms!(&value, Tree, TreeRef, TreeBuf, TreeView);
    }
}

#[test]
fn bytes() {
    // [bits: seven][ends: 7] & then the eight lists, so the header is 29 bytes, & the ends
    // count from the end list at 1
    assert_eq!(encode!(&empty()), join(&[&[0], &[28, 0, 0, 0].repeat(7)]));

    let expected: Vec<u8> = join(&[
        &[1],
        // the ends of the first seven lists
        &le32(36),
        &le32(38),
        &le32(47),
        &le32(55),
        &le32(76),
        &le32(86),
        &le32(88),
        // one: fixed-size elements, back to back
        &[1, 0, 0, 0, 2, 0, 0, 0],
        // two: a `bool` is a bit in a list, which is stored like a bitset
        &[6, 0b01],
        // three: the count, the end of the first string from the ends, & the strings
        &le32(2),
        &le32(5),
        b"a",
        // four: a fixed-size struct
        &[1, 0, 0, 0, 2, 0, 0, 0],
        // five: one variable-size struct has a count & no ends
        &le32(1),
        &UUID_BYTES,
        b"x",
        // six: the count, the end of the first list from the ends, & the lists
        &le32(2),
        &le32(6),
        &[1, 2],
        // seven
        &[5, 0],
        // eight: elements of no size have a count & ends
        &le32(2),
        &le32(4),
    ]);
    assert_eq!(encode!(&filled()), expected);

    // [value][children], where the children are a list of variable-size elements
    let value: Tree = Tree::new(
        1,
        vec![Tree::new(2, Vec::default()), Tree::new(3, Vec::default())],
    );
    let expected: Vec<u8> = join(&[
        &[1, 0, 0, 0],
        &le32(2),
        &le32(8),
        &[2, 0, 0, 0],
        &[3, 0, 0, 0],
    ]);
    assert_eq!(encode!(&value), expected);
}

#[test]
fn fixed_size_elements() {
    let test_cases: &[(&[u8], Option<&[u16]>)] = &[
        (&[], Some(&[])),
        (&[1, 0], Some(&[1])),
        (&[1, 0, 2, 0, 0xFF, 0xFF], Some(&[1, 2, u16::MAX])),
        (&[1], None),
        (&[1, 0, 2], None),
    ];

    for (bytes, expected) in test_cases {
        let decoded: Option<Vec<u16>> = ListRef::<u16>::new(bytes)
            .ok()
            .map(|list: ListRef<'_, u16>| list.decode());
        assert_eq!(decoded.as_deref(), *expected, "bytes: {bytes:?}");
    }
}

#[test]
fn bool_elements() {
    // a list of `bool` is stored like a bitset: the count of unused bits, & then the bits
    let test_cases: &[(&[u8], Option<&[bool]>)] = &[
        (&[], Some(&[])),
        (&[7, 0b1], Some(&[true])),
        (&[5, 0b110], Some(&[false, true, true])),
        (&[0, 0xFF], Some(&[true; 8])),
        (&[7, 0xFF, 0b1], Some(&[true; 9])),
        // no bits after the count of unused bits
        (&[0], None),
        // more than 7 unused bits
        (&[8, 0], None),
        // an unused bit that isn't 0
        (&[7, 0b11], None),
    ];

    for (bytes, expected) in test_cases {
        let decoded: Option<Vec<bool>> = ListRef::<bool>::new(bytes)
            .ok()
            .map(|list: ListRef<'_, bool>| list.decode());
        assert_eq!(decoded.as_deref(), *expected, "bytes: {bytes:?}");
    }

    // a list is written as the bits of its elements, & each element is read from its bit
    let bools: Vec<bool> = (0..10)
        .map(|index: usize| index.is_multiple_of(3))
        .collect();
    let mut written: Vec<u8> = vec![0xAA; 3];
    let end: usize = unsafe { write_value_unchecked(bools.as_slice(), written.as_mut_slice(), 0) };
    assert_eq!(end, 3);
    assert_eq!(written, [6, 0b0100_1001, 0b10]);
    let list: ListRef<'_, bool> = ListRef::new(written.as_slice()).unwrap();
    assert_eq!(list.len(), 10);
    assert_eq!(list.get(8), Some(false));
    assert_eq!(list.get(9), Some(true));
    assert_eq!(list.get(10), None);
    assert_eq!(list.decode(), bools);

    // by their bytes, [false] is [7, 0] & [true, true] is [6, 3], unlike in the order of the type
    let (one, two): (Vec<bool>, Vec<bool>) = (vec![false], vec![true, true]);
    assert_eq!(one.cmp(&two), Ordering::Less);
    assert_eq!(one.cmp_element_bytes(&two), Ordering::Greater);
}

#[test]
fn variable_size_elements() {
    let test_cases: &[(&[u8], Option<&[&str]>)] = &[
        (&[], Some(&[])),
        (&[1, 0, 0, 0], Some(&[""])),
        (&[1, 0, 0, 0, b'h', b'i'], Some(&["hi"])),
        (&[2, 0, 0, 0, 5, 0, 0, 0, b'a'], Some(&["a", ""])),
        (&[2, 0, 0, 0, 4, 0, 0, 0, b'a'], Some(&["", "a"])),
        (
            &[3, 0, 0, 0, 10, 0, 0, 0, 10, 0, 0, 0, b'h', b'i', b'y', b'o'],
            Some(&["hi", "", "yo"]),
        ),
        // a count of 0
        (&[0, 0, 0, 0], None),
        // shorter than the count
        (&[1, 0, 0], None),
        // shorter than the count & the ends
        (&[2, 0, 0, 0], None),
        (&[3, 0, 0, 0, 12, 0, 0, 0], None),
        // an end before the elements
        (&[2, 0, 0, 0, 3, 0, 0, 0, b'a'], None),
        // an end past the end of the list
        (&[2, 0, 0, 0, 6, 0, 0, 0, b'a'], None),
        // the ends go down
        (&[3, 0, 0, 0, 10, 0, 0, 0, 9, 0, 0, 0, b'h', b'i'], None),
        // an invalid element
        (&[1, 0, 0, 0, 0xFF], None),
    ];

    for (bytes, expected) in test_cases {
        let decoded: Option<Vec<String>> = ListRef::<String>::new(bytes)
            .ok()
            .map(|list: ListRef<'_, String>| list.decode());
        let expected: Option<Vec<String>> =
            expected.map(|expected: &[&str]| expected.iter().map(|text: &&str| s(text)).collect());
        assert_eq!(decoded, expected, "bytes: {bytes:?}");
    }
}

#[test]
fn elements_of_no_size() {
    let test_cases: &[(&[u8], Option<usize>)] = &[
        (&[], Some(0)),
        (&[1, 0, 0, 0], Some(1)),
        (&[2, 0, 0, 0, 4, 0, 0, 0], Some(2)),
        (&[3, 0, 0, 0, 8, 0, 0, 0, 8, 0, 0, 0], Some(3)),
        (&[0, 0, 0, 0], None),
        (&[1, 0, 0, 0, 0], None),
        // the ends bound the count by the length of the bytes
        (&[2, 0, 0, 0], None),
        (&[2, 0, 0, 0, 3, 0, 0, 0], None),
        (&[2, 0, 0, 0, 4, 0, 0, 0, 0], None),
    ];

    for (bytes, expected) in test_cases {
        let len: Option<usize> = ListRef::<Empty>::new(bytes)
            .ok()
            .map(|list: ListRef<'_, Empty>| list.len());
        assert_eq!(len, *expected, "bytes: {bytes:?}");
    }
}

#[test]
fn getters() {
    let value: ListFields = filled();
    let bytes: Vec<u8> = encode!(&value);
    let encoded: ListFieldsRef<'_> = ListFieldsRef::new(bytes.as_slice()).unwrap();

    assert_eq!(encoded.one().len(), 2);
    assert_eq!(encoded.one().get(1), Some(2));
    assert_eq!(encoded.one().get(2), None);
    assert_eq!(encoded.two().iter().collect::<Vec<bool>>(), [true, false]);
    assert_eq!(encoded.three().iter().collect::<Vec<&str>>(), ["a", ""]);
    assert_eq!(encoded.four().get(0).unwrap().y(), 2);
    assert_eq!(encoded.five().get(0).unwrap().two(), "x");
    assert_eq!(encoded.six().get(0).unwrap().as_bytes(), [1, 2]);
    assert!(encoded.six().get(1).unwrap().is_empty());
    assert_eq!(encoded.seven().unwrap().decode(), [5]);
    assert_eq!(encoded.eight().len(), 2);

    // a view reads the same elements from either form
    let views: [ListFieldsView<'_>; 2] =
        [ListFieldsView::from(&value), ListFieldsView::from(encoded)];
    for view in views {
        assert_eq!(view.one().len(), 2);
        assert_eq!(view.one().get(0), Some(1));
        assert_eq!(view.three().iter().collect::<Vec<&str>>(), ["a", ""]);
        assert_eq!(view.four().get(0).unwrap().x(), 1);
        assert_eq!(view.eight().len(), 2);
        assert!(view.seven().is_some());
    }
    assert_eq!(ListView::from(value.one()), ListView::from(encoded.one()));
    assert_ne!(ListView::from(value.one()), ListView::from(&[1u32][..]));
}

#[test]
fn setters() {
    // a buf replaces a whole list
    let mut buf: ListFieldsBuf = ListFieldsBuf::try_from(&empty()).unwrap();
    let value: ListFields = filled();
    buf.set_one(value.one()).unwrap();
    buf.set_two(value.two()).unwrap();
    buf.set_three(value.three()).unwrap();
    buf.set_four(value.four()).unwrap();
    buf.set_five(value.five()).unwrap();
    buf.set_six(value.six()).unwrap();
    match value.seven() {
        Some(seven) => buf.set_seven(seven).unwrap(),
        None => buf.clear_seven(),
    }
    buf.set_eight(value.eight()).unwrap();
    assert_eq!(buf.as_bytes(), encode!(&value));

    buf.set_three(&Vec::<String>::default()).unwrap();
    buf.clear_seven();
    buf.set_eight(&Vec::<Empty>::default()).unwrap();
    let expected: ListFields = filled()
        .with_three(Vec::default())
        .with_seven(None)
        .with_eight(Vec::default());
    assert_eq!(buf.as_bytes(), encode!(&expected));

    // a buf sets one element of a list, & a `bool` element is one bit of it
    buf.set_two_at(1, &true).unwrap();
    assert_eq!(buf.as_ref().two().decode(), [true, true]);
    assert!(buf.set_two_at(2, &true).is_err());

    let mut buf: TreeBuf = TreeBuf::try_from(&Tree::new(1, Vec::default())).unwrap();
    buf.set_value(7);
    buf.set_children(&[Tree::new(2, Vec::default())][..])
        .unwrap();
    assert_eq!(
        buf.decode(),
        Tree::new(7, vec![Tree::new(2, Vec::default())])
    );
}

#[test]
fn text_run() {
    // the strings of a list are checked as one run of text, so a string can't end in the middle
    // of a character even when the run is valid
    let e_acute: &[u8] = "é".as_bytes();
    let test_cases: Vec<(Vec<u8>, bool)> = vec![
        // ["é", "a"]
        (join(&[&le32(2), &le32(6), e_acute, b"a"]), true),
        // ["", "é"]
        (join(&[&le32(2), &le32(4), e_acute]), true),
        // the end splits "é"
        (join(&[&le32(2), &le32(5), e_acute]), false),
        // the run isn't UTF-8
        (join(&[&le32(2), &le32(5), b"a", &[0xFF]]), false),
    ];
    for (bytes, is_valid) in test_cases {
        assert_eq!(
            ListRef::<String>::new(bytes.as_slice()).is_ok(),
            is_valid,
            "{bytes:?}"
        );
        assert_eq!(
            ArrayRef::<String, 2>::new(&bytes[4..]).is_ok(),
            is_valid,
            "{bytes:?}"
        );
    }
}
