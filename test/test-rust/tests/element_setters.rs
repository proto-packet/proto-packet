#[macro_use]
mod support;

use proto_packet::Error;
use proto_packet::types::Float32;
use proto_packet_test::messages::collections::{Collections, CollectionsBuf, Entry};
use proto_packet_test::structs::arrays::{
    ArrayFields, ArrayFieldsBuf, ArrayFieldsMut, ArrayFieldsViewMut,
};
use proto_packet_test::structs::empty::Empty;
use proto_packet_test::structs::maps::{MapFields, MapFieldsBuf};
use proto_packet_test::structs::nested::Point;
use proto_packet_test::structs::types::SpecialTypes;
use std::collections::BTreeMap;
use support::{s, uuid};

/// The `ArrayFields` the tests set the elements of.
fn arrays() -> ArrayFields {
    ArrayFields::new(
        [1.0, 2.0, 3.0].map(Float32::new),
        [true, false],
        [Point::new(1, 2), Point::new(3, 4)],
        [[1, 2, 3], [4, 5, 6]],
        None,
        vec![[1, 2], [3, 4]],
        [s("a"), s("bc")],
        None,
    )
}

#[test]
fn array_elements() {
    // a native element is set in place, and an index past the last element changes nothing
    let mut expected: ArrayFields = arrays();
    assert_eq!(
        expected.set_one_at(1, Float32::new(9.0)),
        Some(Float32::new(2.0))
    );
    assert_eq!(expected.set_two_at(1, true), Some(false));
    assert_eq!(
        expected.set_three_at(0, Point::new(7, 7)),
        Some(Point::new(1, 2))
    );
    assert_eq!(expected.set_four_at(1, [0, 0, 0]), Some([4, 5, 6]));
    assert_eq!(expected.set_one_at(3, Float32::new(0.0)), None);
    assert_eq!(expected.set_six_at(2, [0, 0]), None);

    // an element of an array in the header is set in place by a mut, a view mut and a buf
    let mut bytes: Vec<u8> = encode!(&arrays());
    let mut encoded: ArrayFieldsMut<'_> = ArrayFieldsMut::new(bytes.as_mut_slice()).unwrap();
    encoded.set_one_at(1, Float32::new(9.0)).unwrap();
    encoded.set_two_at(1, true).unwrap();
    encoded.set_three_at(0, Point::new(7, 7)).unwrap();
    encoded.set_four_at(1, [0, 0, 0]).unwrap();
    assert_eq!(
        encoded.set_one_at(3, Float32::new(0.0)),
        Err(Error::IndexOutOfRange)
    );
    assert_eq!(bytes, encode!(&expected));

    let mut native: ArrayFields = arrays();
    let mut buf: ArrayFieldsBuf = ArrayFieldsBuf::try_from(&arrays()).unwrap();
    let views: [ArrayFieldsViewMut<'_>; 2] = [
        ArrayFieldsViewMut::from(&mut native),
        ArrayFieldsViewMut::from(&mut buf),
    ];
    for mut view in views {
        view.set_one_at(1, Float32::new(9.0)).unwrap();
        view.set_two_at(1, true).unwrap();
        view.set_three_at(0, Point::new(7, 7)).unwrap();
        view.set_four_at(1, [0, 0, 0]).unwrap();
        assert_eq!(view.set_two_at(2, true), Err(Error::IndexOutOfRange));
    }
    assert_eq!(native, expected);
    assert_eq!(buf.as_bytes(), encode!(&expected).as_slice());

    // an element of a list or an array in the tail is set by writing the field again
    let mut buf: ArrayFieldsBuf = ArrayFieldsBuf::try_from(&arrays()).unwrap();
    buf.set_six_at(1, &[9, 9]).unwrap();
    buf.set_seven_at(0, "long text").unwrap();
    assert_eq!(buf.set_six_at(2, &[0, 0]), Err(Error::IndexOutOfRange));
    assert_eq!(buf.set_seven_at(2, ""), Err(Error::IndexOutOfRange));
    let mut expected: ArrayFields = arrays();
    expected.set_six_at(1, [9, 9]);
    expected.set_seven_at(0, s("long text"));
    assert_eq!(buf.as_bytes(), encode!(&expected).as_slice());
    assert!(ArrayFieldsBuf::new(buf.into_bytes()).is_ok());
}

#[test]
fn optional_elements() {
    // an absent array has no elements in any form
    let mut native: ArrayFields = arrays();
    assert_eq!(native.set_five_at(0, 1), None);
    assert_eq!(native.set_eight_at(0, vec![1]), None);
    let mut bytes: Vec<u8> = encode!(&arrays());
    let mut encoded: ArrayFieldsMut<'_> = ArrayFieldsMut::new(bytes.as_mut_slice()).unwrap();
    assert_eq!(encoded.set_five_at(0, 1), Err(Error::IndexOutOfRange));
    let mut buf: ArrayFieldsBuf = ArrayFieldsBuf::try_from(&arrays()).unwrap();
    assert_eq!(buf.set_five_at(0, 1), Err(Error::IndexOutOfRange));
    assert_eq!(buf.set_eight_at(0, &[1u8][..]), Err(Error::IndexOutOfRange));
    assert_eq!(buf.as_bytes(), encode!(&arrays()).as_slice());

    // an element of a present array is set in every form
    let present: ArrayFields = arrays()
        .with_five(Some([1, 2, 3, 4]))
        .with_eight(Some([vec![1], vec![2]]));
    let mut expected: ArrayFields = present.clone();
    assert_eq!(expected.set_five_at(1, 9), Some(2));
    assert_eq!(expected.set_eight_at(0, vec![7, 7]), Some(vec![1]));
    let mut buf: ArrayFieldsBuf = ArrayFieldsBuf::try_from(&present).unwrap();
    buf.set_five_at(1, 9).unwrap();
    buf.set_eight_at(0, &[7u8, 7][..]).unwrap();
    assert_eq!(buf.as_bytes(), encode!(&expected).as_slice());

    // the element that is in the header is set through the view too
    let mut native: ArrayFields = present.clone();
    let mut buf: ArrayFieldsBuf = ArrayFieldsBuf::try_from(&present).unwrap();
    let views: [ArrayFieldsViewMut<'_>; 2] = [
        ArrayFieldsViewMut::from(&mut native),
        ArrayFieldsViewMut::from(&mut buf),
    ];
    for mut view in views {
        view.set_five_at(1, 9).unwrap();
        assert_eq!(view.set_five_at(4, 9), Err(Error::IndexOutOfRange));
    }
    assert_eq!(native, present.clone().with_five(Some([1, 9, 3, 4])));
    assert_eq!(buf.as_bytes(), encode!(&native).as_slice());

    // an absent map gets its first entry, and a key is never removed from it
    let absent: MapFields = MapFields::new(
        BTreeMap::default(),
        BTreeMap::default(),
        BTreeMap::default(),
        BTreeMap::default(),
        BTreeMap::default(),
        None,
        BTreeMap::default(),
    );
    let key: proto_packet::types::Uuid = uuid();
    let value: [Float32; 2] = [Float32::new(1.0), Float32::new(2.0)];
    let mut native: MapFields = absent.clone();
    let mut buf: MapFieldsBuf = MapFieldsBuf::try_from(&absent).unwrap();
    assert_eq!(native.remove_six_entry(&key), None);
    assert_eq!(buf.remove_six_entry(&key), Ok(false));
    assert_eq!(native.set_six_entry(key, value), None);
    buf.set_six_entry(&key, &value).unwrap();
    assert_eq!(native.six(), Some(&BTreeMap::from([(key, value)])));
    assert_eq!(buf.as_bytes(), encode!(&native).as_slice());
    assert!(MapFieldsBuf::new(buf.into_bytes()).is_ok());
}

#[test]
fn map_entries() {
    let native: MapFields = MapFields::new(
        BTreeMap::from([(1, 10), (3, 30)]),
        BTreeMap::from([(s("b"), s("x"))]),
        BTreeMap::default(),
        BTreeMap::default(),
        BTreeMap::default(),
        None,
        BTreeMap::from([(4, Empty::new())]),
    );
    let mut buf: MapFieldsBuf = MapFieldsBuf::try_from(&native).unwrap();
    let mut expected: MapFields = native.clone();

    // a key is added in order, and a key that is there gets the new value
    for (key, value) in [(2, 20), (3, 33), (0, 0), (9, u64::MAX)] {
        buf.set_one_entry(&key, &value).unwrap();
        expected.set_one_entry(key, value);
    }
    buf.set_two_entry("a", "y").unwrap();
    expected.set_two_entry(s("a"), s("y"));
    let special: SpecialTypes = SpecialTypes::new(uuid(), s("v"));
    buf.set_three_entry(&Point::new(1, 2), &special).unwrap();
    expected.set_three_entry(Point::new(1, 2), special);
    buf.set_seven_entry(&2, &Empty::new()).unwrap();
    expected.set_seven_entry(2, Empty::new());
    assert_eq!(buf.as_bytes(), encode!(&expected).as_slice());

    // a removed key is gone, and a key that isn't there changes nothing
    assert_eq!(buf.remove_one_entry(&1), Ok(true));
    assert_eq!(expected.remove_one_entry(&1), Some(10));
    assert_eq!(buf.remove_one_entry(&5), Ok(false));
    for key in ["a", "b"] {
        assert_eq!(buf.remove_two_entry(key), Ok(true), "key: {key}");
        expected.remove_two_entry(key);
    }
    assert_eq!(buf.as_bytes(), encode!(&expected).as_slice());
    assert!(MapFieldsBuf::new(buf.into_bytes()).is_ok());
}

#[test]
fn message_elements() {
    let mut buf: CollectionsBuf = CollectionsBuf::try_from(&Collections::default()).unwrap();

    // an absent field has no elements, and an absent map gets its first entry
    assert_eq!(buf.set_one_at(0, &1), Err(Error::IndexOutOfRange));
    assert_eq!(buf.set_four_at(0, &1), Err(Error::IndexOutOfRange));
    buf.set_seven_entry("k", &5).unwrap();

    buf.set_one(&[1u32, 2, 3][..]).unwrap();
    buf.set_one_at(2, &9).unwrap();
    buf.set_two(&[s("a"), s("b")][..]).unwrap();
    buf.set_two_at(0, "long").unwrap();
    buf.set_three(&[Entry::default()][..]).unwrap();
    let entry: Entry = Entry::default().with_key(Some(s("e"))).with_value(Some(4));
    buf.set_three_at(0, &entry).unwrap();
    buf.set_four(Some(&[1, 2, 3])).unwrap();
    buf.set_four_at(1, &7).unwrap();
    let expected: Collections = Collections::default()
        .with_one(Some(vec![1, 2, 9]))
        .with_two(Some(vec![s("long"), s("b")]))
        .with_three(Some(vec![entry]))
        .with_four(Some([1, 7, 3]))
        .with_seven(Some(BTreeMap::from([(s("k"), 5)])));
    assert_eq!(buf, expected);

    // removing the last entry leaves an empty map
    assert_eq!(buf.remove_seven_entry("k"), Ok(true));
    assert_eq!(buf, expected.with_seven(Some(BTreeMap::default())));
    assert!(CollectionsBuf::new(buf.into_bytes()).is_ok());
}
