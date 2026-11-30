#[macro_use]
mod support;

use proto_packet::io::{EncodedMap, MapView};
use proto_packet::types::{Float32, Float64, Uuid};
use proto_packet_test::structs::empty::Empty;
use proto_packet_test::structs::maps::{MapFields, MapFieldsBuf, MapFieldsRef, MapFieldsView};
use proto_packet_test::structs::nested::Point;
use proto_packet_test::structs::types::SpecialTypes;
use std::collections::BTreeMap;
use support::{UUID_BYTES, join, le32, uuid};

/// Creates a `String` from the `text`.
fn s(text: &str) -> String {
    text.to_string()
}

/// The `MapFields` with every map empty.
fn empty() -> MapFields {
    MapFields::new(
        BTreeMap::default(),
        BTreeMap::default(),
        BTreeMap::default(),
        BTreeMap::default(),
        BTreeMap::default(),
        None,
        BTreeMap::default(),
    )
}

/// The `MapFields` with entries in every map.
fn filled() -> MapFields {
    MapFields::new(
        BTreeMap::from([(1, 10)]),
        BTreeMap::from([(s("a"), s("x")), (s("bc"), s(""))]),
        BTreeMap::from([(Point::new(1, 2), SpecialTypes::new(uuid(), s("y")))]),
        BTreeMap::from([(vec![1], vec![s("q")])]),
        BTreeMap::from([(7, BTreeMap::from([(1, true), (2, false)]))]),
        Some(BTreeMap::from([(
            uuid(),
            [Float32::new(1.0), Float32::new(2.0)],
        )])),
        BTreeMap::from([(5, Empty::new()), (9, Empty::new())]),
    )
}

#[test]
fn forms() {
    let values: Vec<MapFields> = vec![
        empty(),
        filled(),
        empty().with_six(Some(BTreeMap::default())),
        filled()
            .with_one(BTreeMap::from([(3, 0), (1, u64::MAX), (2, 5)]))
            .with_two(BTreeMap::from([(s(""), s("")), (s("a"), s("long text"))]))
            .with_three(BTreeMap::from([
                (Point::new(2, 0), SpecialTypes::new(uuid(), s(""))),
                (Point::new(1, 9), SpecialTypes::new(Uuid::nil(), s("z"))),
            ]))
            .with_four(BTreeMap::from([
                (vec![], vec![]),
                (vec![1], vec![s(""), s("b")]),
                (vec![1, 0], vec![s("c")]),
            ]))
            .with_five(BTreeMap::from([
                (1, BTreeMap::default()),
                (
                    2,
                    (0..9).map(|key: u8| (key, key.is_multiple_of(2))).collect(),
                ),
            ]))
            .with_six(None)
            .with_seven((0..5).map(|key: u32| (key, Empty::new())).collect()),
    ];
    for value in values {
        check_forms!(&value, MapFields, MapFieldsRef, MapFieldsBuf, MapFieldsView);
    }
}

#[test]
fn bytes() {
    // [bits: six][ends: 6] & then the seven maps, so the header is 25 bytes, & the ends
    // count from the end list at 1
    assert_eq!(encode!(&empty()), join(&[&[0], &[24, 0, 0, 0].repeat(6)]));

    let expected: Vec<u8> = join(&[
        &[1],
        // the ends of the first six maps
        &le32(40),
        &le32(60),
        &le32(89),
        &le32(103),
        &le32(115),
        &le32(143),
        // one: the keys end, a key & its value
        &le32(8),
        &[1, 0, 0, 0],
        &[10, 0, 0, 0, 0, 0, 0, 0],
        // two: the keys are a list with a count & an end from its ends, & the values have only
        // an end
        &le32(15),
        &le32(2),
        &le32(5),
        b"a",
        b"bc",
        &le32(5),
        b"x",
        // three: one value has no end
        &le32(12),
        &[1, 0, 0, 0, 2, 0, 0, 0],
        &UUID_BYTES,
        b"y",
        // four: a key that is a list & a value that is a list
        &le32(9),
        &le32(1),
        &[1],
        &le32(1),
        b"q",
        // five: a value that is a map, whose `bool` values are bits
        &le32(5),
        &[7],
        &le32(6),
        &[1, 2],
        &[0b01],
        // six: a value that is an array
        &le32(20),
        &UUID_BYTES,
        &[0, 0, 0x80, 0x3F],
        &[0, 0, 0, 0x40],
        // seven: values of no size are no bytes
        &le32(12),
        &[5, 0, 0, 0],
        &[9, 0, 0, 0],
    ]);
    assert_eq!(encode!(&filled()), expected);
}

#[test]
fn fixed_size_entries() {
    type TestCase<'a> = (&'a [u8], Option<&'a [(u8, u16)]>);
    let test_cases: &[TestCase<'_>] = &[
        (&[], Some(&[])),
        (&[5, 0, 0, 0, 1, 10, 0], Some(&[(1, 10)])),
        (&[6, 0, 0, 0, 1, 2, 10, 0, 20, 0], Some(&[(1, 10), (2, 20)])),
        // shorter than the keys end
        (&[5, 0, 0], None),
        // no keys
        (&[4, 0, 0, 0], None),
        (&[4, 0, 0, 0, 10, 0], None),
        // the keys end past the end of the map
        (&[9, 0, 0, 0, 1, 10, 0], None),
        // the keys go down, or two are equal
        (&[6, 0, 0, 0, 2, 1, 10, 0, 20, 0], None),
        (&[6, 0, 0, 0, 1, 1, 10, 0, 20, 0], None),
        // the values aren't the size of a value for each key
        (&[6, 0, 0, 0, 1, 2, 10, 0], None),
        (&[6, 0, 0, 0, 1, 2, 10, 0, 20], None),
        (&[6, 0, 0, 0, 1, 2, 10, 0, 20, 0, 30, 0], None),
        (&[6, 0, 0, 0, 1, 2], None),
    ];

    for (bytes, expected) in test_cases {
        let decoded: Option<BTreeMap<u8, u16>> = EncodedMap::<u8, u16>::new(bytes)
            .ok()
            .map(|map: EncodedMap<'_, u8, u16>| map.decode());
        let expected: Option<BTreeMap<u8, u16>> =
            expected.map(|expected: &[(u8, u16)]| expected.iter().copied().collect());
        assert_eq!(decoded, expected, "bytes: {bytes:?}");
    }
}

#[test]
fn variable_size_entries() {
    type TestCase<'a> = (&'a [u8], Option<&'a [(&'a str, &'a str)]>);
    let test_cases: &[TestCase<'_>] = &[
        // one entry: the keys are a list with a count, & the value is all of the values
        (
            &[9, 0, 0, 0, 1, 0, 0, 0, b'k', b'v', b'v'],
            Some(&[("k", "vv")]),
        ),
        (&[9, 0, 0, 0, 1, 0, 0, 0, b'k'], Some(&[("k", "")])),
        // two entries: the values have the end of the first value & no count
        (
            &[
                15, 0, 0, 0, 2, 0, 0, 0, 5, 0, 0, 0, b'a', b'b', b'c', 5, 0, 0, 0, b'x', b'y', b'z',
            ],
            Some(&[("a", "x"), ("bc", "yz")]),
        ),
        // the values are shorter than their end
        (
            &[
                15, 0, 0, 0, 2, 0, 0, 0, 5, 0, 0, 0, b'a', b'b', b'c', 5, 0, 0,
            ],
            None,
        ),
        // an end before the values
        (
            &[
                15, 0, 0, 0, 2, 0, 0, 0, 5, 0, 0, 0, b'a', b'b', b'c', 3, 0, 0, 0, b'x',
            ],
            None,
        ),
        // an end past the end of the values
        (
            &[
                15, 0, 0, 0, 2, 0, 0, 0, 5, 0, 0, 0, b'a', b'b', b'c', 6, 0, 0, 0, b'x',
            ],
            None,
        ),
        // an invalid value
        (&[9, 0, 0, 0, 1, 0, 0, 0, b'k', 0xFF], None),
        // an invalid key list
        (&[8, 0, 0, 0, 0, 0, 0, 0, b'v'], None),
    ];

    for (bytes, expected) in test_cases {
        let decoded: Option<BTreeMap<String, String>> = EncodedMap::<String, String>::new(bytes)
            .ok()
            .map(|map: EncodedMap<'_, String, String>| map.decode());
        let expected: Option<BTreeMap<String, String>> =
            expected.map(|expected: &[(&str, &str)]| {
                expected
                    .iter()
                    .map(|(key, value): &(&str, &str)| (s(key), s(value)))
                    .collect()
            });
        assert_eq!(decoded, expected, "bytes: {bytes:?}");
    }
}

#[test]
fn bool_entries() {
    // a `bool` key is a byte, since the keys are a list
    let map: EncodedMap<'_, bool, u8> = EncodedMap::new(&[6, 0, 0, 0, 0, 1, 7, 9]).unwrap();
    assert_eq!(map.decode(), BTreeMap::from([(false, 7), (true, 9)]));
    assert!(EncodedMap::<bool, u8>::new(&[6, 0, 0, 0, 1, 0, 7, 9]).is_err());

    // a `bool` value is a bit, since the values are stored like an array
    type TestCase<'a> = (&'a [u8], Option<&'a [(u8, bool)]>);
    let test_cases: &[TestCase<'_>] = &[
        (&[6, 0, 0, 0, 1, 2, 0b10], Some(&[(1, false), (2, true)])),
        (&[5, 0, 0, 0, 1, 0b1], Some(&[(1, true)])),
        (&[6, 0, 0, 0, 1, 2, 0b100], None),
        (&[6, 0, 0, 0, 1, 2, 1, 0], None),
        (&[6, 0, 0, 0, 1, 2], None),
    ];
    for (bytes, expected) in test_cases {
        let decoded: Option<BTreeMap<u8, bool>> = EncodedMap::<u8, bool>::new(bytes)
            .ok()
            .map(|map: EncodedMap<'_, u8, bool>| map.decode());
        let expected: Option<BTreeMap<u8, bool>> =
            expected.map(|expected: &[(u8, bool)]| expected.iter().copied().collect());
        assert_eq!(decoded, expected, "bytes: {bytes:?}");
    }
}

#[test]
fn entries_of_no_size() {
    // values of no size are no bytes, so the map is its keys
    let set: EncodedMap<'_, u8, Empty> = EncodedMap::new(&[7, 0, 0, 0, 1, 2, 3]).unwrap();
    assert_eq!(set.len(), 3);
    assert!(set.get(&2).is_some());
    assert!(set.get(&4).is_none());
    assert!(EncodedMap::<u8, Empty>::new(&[7, 0, 0, 0, 1, 2, 3, 0]).is_err());

    // every key of no size is equal, so there can be one entry
    let one: EncodedMap<'_, Empty, u8> = EncodedMap::new(&[8, 0, 0, 0, 1, 0, 0, 0, 9]).unwrap();
    assert_eq!(one.decode(), BTreeMap::from([(Empty::new(), 9)]));
    assert!(EncodedMap::<Empty, u8>::new(&[12, 0, 0, 0, 2, 0, 0, 0, 8, 0, 0, 0, 9, 9]).is_err());
}

#[test]
fn key_order() {
    // the keys of a native map are in the order of the format, so each map encodes & reads back
    fn check<K>(keys: Vec<K>)
    where
        K: proto_packet::io::Element + Clone + std::fmt::Debug,
    {
        let map: BTreeMap<K, u8> = keys
            .iter()
            .cloned()
            .enumerate()
            .map(|(index, key): (usize, K)| (key, index as u8))
            .collect();
        let len: usize = proto_packet::io::map_len(Some(&map)).unwrap();
        let mut bytes: Vec<u8> = vec![0; len];
        unsafe { proto_packet::io::encode_map_unchecked(Some(&map), bytes.as_mut_slice(), 0) };
        let encoded: EncodedMap<'_, K, u8> = EncodedMap::new(bytes.as_slice()).unwrap();
        assert_eq!(encoded.decode(), map, "{keys:?}");
        for (key, value) in &map {
            assert_eq!(encoded.get(key), Some(*value), "{keys:?}");
        }
        assert!(MapView::from(&map) == MapView::from(encoded), "{keys:?}");
    }

    check::<bool>(vec![true, false]);
    check::<u16>(vec![256, 1, 255, 0, u16::MAX]);
    check::<i32>(vec![-1, 1, i32::MIN, 0, i32::MAX]);
    check::<char>(vec!['b', 'a', '\u{10FFFF}', '\0']);
    check::<Float64>(
        [f64::NAN, 1.5, -1.5, 0.0, f64::INFINITY, f64::NEG_INFINITY]
            .map(Float64::new)
            .to_vec(),
    );
    check::<Uuid>(vec![Uuid::max(), uuid(), Uuid::nil()]);
    check::<String>(vec![s("b"), s(""), s("ab"), s("a"), s("B")]);
    check::<Point>(vec![Point::new(2, 1), Point::new(1, 9), Point::new(1, 0)]);
    check::<Vec<u8>>(vec![vec![1, 0], vec![], vec![1], vec![0, 9]]);
    check::<[bool; 2]>(vec![
        [true, true],
        [false, true],
        [true, false],
        [false, false],
    ]);
}

#[test]
fn getters() {
    let value: MapFields = filled();
    let bytes: Vec<u8> = encode!(&value);
    let encoded: MapFieldsRef<'_> = MapFieldsRef::new(bytes.as_slice()).unwrap();

    assert_eq!(encoded.one().get(&1), Some(10));
    assert_eq!(encoded.one().get(&2), None);
    assert_eq!(encoded.two().get_by_ref("a"), Some("x"));
    assert_eq!(encoded.two().get(&s("bc")), Some(""));
    assert_eq!(
        encoded.two().keys().iter().collect::<Vec<&str>>(),
        ["a", "bc"]
    );
    assert_eq!(encoded.three().get(&Point::new(1, 2)).unwrap().two(), "y");
    assert_eq!(encoded.four().len(), 1);
    assert_eq!(encoded.five().get(&7).unwrap().get(&1), Some(true));
    assert_eq!(encoded.five().get(&7).unwrap().get(&2), Some(false));
    assert_eq!(encoded.six().unwrap().len(), 1);
    assert_eq!(encoded.seven().len(), 2);
    assert!(encoded.seven().get(&9).is_some());

    let views: [MapFieldsView<'_>; 2] = [MapFieldsView::from(&value), MapFieldsView::from(encoded)];
    for view in views {
        assert_eq!(view.one().get(&1), Some(10));
        assert_eq!(view.two().len(), 2);
        assert_eq!(view.two().get(&s("a")), Some("x"));
        assert_eq!(view.seven().len(), 2);
        assert!(view.six().is_some());
    }
}

#[test]
fn setters() {
    // a buf replaces a whole map
    let value: MapFields = filled();
    let mut buf: MapFieldsBuf = MapFieldsBuf::try_from(&empty()).unwrap();
    buf.set_one(value.one()).unwrap();
    buf.set_two(value.two()).unwrap();
    buf.set_three(value.three()).unwrap();
    buf.set_four(value.four()).unwrap();
    buf.set_five(value.five()).unwrap();
    buf.set_six(value.six()).unwrap();
    buf.set_seven(value.seven()).unwrap();
    assert_eq!(buf.as_bytes(), encode!(&value));

    buf.set_two(&BTreeMap::default()).unwrap();
    buf.set_six(None).unwrap();
    buf.set_seven(&BTreeMap::default()).unwrap();
    let expected: MapFields = filled()
        .with_two(BTreeMap::default())
        .with_six(None)
        .with_seven(BTreeMap::default());
    assert_eq!(buf.as_bytes(), encode!(&expected));
}
