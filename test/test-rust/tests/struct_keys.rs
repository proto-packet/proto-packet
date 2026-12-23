#[macro_use]
mod support;

use proto_packet::Error;
use proto_packet::io::{Element, MapRef};
use proto_packet::types::{Date, Float32, Uuid};
use proto_packet_test::messages::nested::Label;
use proto_packet_test::structs::keys::{
    KeyOrder, KeyOrderBuf, KeyOrderRef, KeyOrderView, Labeled, LabeledBuf, LabeledRef, LabeledView,
    Pair, PairBuf, PairRef, PairView,
};
use std::collections::BTreeMap;
use support::{UUID_BYTES, bits, join, le16, le32, uuid};

/// The number of maps of a `KeyOrder`, each an entry of its tail.
const MAPS: usize = 10;

/// Creates a `KeyOrder` with every map empty.
fn empty() -> KeyOrder {
    KeyOrder::new(
        BTreeMap::default(),
        BTreeMap::default(),
        BTreeMap::default(),
        BTreeMap::default(),
        BTreeMap::default(),
        BTreeMap::default(),
        BTreeMap::default(),
        BTreeMap::default(),
        BTreeMap::default(),
        BTreeMap::default(),
    )
}

/// Gets the bytes of a `KeyOrder` with the `map` at the `index`, and every other map empty.
fn key_order_bytes(index: usize, map: &[u8]) -> Vec<u8> {
    let header: usize = 4 * (MAPS - 1);
    let mut bytes: Vec<u8> = Vec::default();
    for entry in 0..MAPS - 1 {
        let end: usize = if entry < index {
            header
        } else {
            header + map.len()
        };
        bytes.extend(le32(end as u32));
    }
    bytes.extend(map);
    bytes
}

/// Gets the bytes of a map with the bytes of its `keys` list and of its `values` array.
fn map_bytes(keys: &[u8], values: &[u8]) -> Vec<u8> {
    join(&[&le32(4 + keys.len() as u32), keys, values])
}

/// Gets the bytes of a list of the variable-size `elements`: the count, the ends and the elements.
///
/// # Note
/// - The ends count from the start of the end list, which is after the count.
fn list_bytes(elements: &[&[u8]]) -> Vec<u8> {
    let mut ends: Vec<u8> = Vec::default();
    let mut end: usize = 4 * (elements.len() - 1);
    for element in &elements[..elements.len() - 1] {
        end += element.len();
        ends.extend(le32(end as u32));
    }
    join(&[&le32(elements.len() as u32), &ends, &elements.concat()])
}

/// Checks that every form encodes the `value` as the `map` at the `index`.
fn check_key_order(value: &KeyOrder, index: usize, map: &[u8]) {
    let bytes: Vec<u8> = check_forms!(value, KeyOrder, KeyOrderRef, KeyOrderBuf, KeyOrderView);
    assert_eq!(bytes, key_order_bytes(index, map), "{value:?}");
}

/// Creates a `Labeled` with the `text` and the `number`.
fn labeled(text: &str, number: u8) -> Labeled {
    Labeled::new(Label::default().with_text(Some(text.to_string())), number)
}

/// Gets the bytes of a `Labeled` with the `text` and the `number`: [number][label: header, text]
fn labeled_bytes(text: &str, number: u8) -> Vec<u8> {
    join(&[&[number], &le16(0), &bits(&[1]), text.as_bytes()])
}

#[test]
fn forms() {
    for value in [Pair::new(None, 1), Pair::new(Some(2), u16::MAX)] {
        check_forms!(&value, Pair, PairRef, PairBuf, PairView);
    }
    for value in [labeled("", 0), labeled("a", u8::MAX)] {
        check_forms!(&value, Labeled, LabeledRef, LabeledBuf, LabeledView);
    }
}

#[test]
fn signed_by_number() {
    let value: KeyOrder = empty().with_signed(BTreeMap::from([(-1, 1), (0, 2), (1, 3)]));
    let keys: Vec<u8> = join(&[
        &(-1i32).to_le_bytes(),
        &0i32.to_le_bytes(),
        &1i32.to_le_bytes(),
    ]);
    check_key_order(&value, 0, &map_bytes(&keys, &[1, 2, 3]));

    // the keys in the order of their bytes
    let keys: Vec<u8> = join(&[
        &0i32.to_le_bytes(),
        &1i32.to_le_bytes(),
        &(-1i32).to_le_bytes(),
    ]);
    assert_eq!(
        MapRef::<i32, u8>::validate(&map_bytes(&keys, &[2, 3, 1])),
        Err(Error::InvalidMap)
    );
}

#[test]
fn chars_by_number() {
    let value: KeyOrder = empty().with_chars(BTreeMap::from([('a', 1), ('\u{100}', 2)]));
    let keys: Vec<u8> = join(&[&le32(0x61), &le32(0x100)]);
    check_key_order(&value, 1, &map_bytes(&keys, &[1, 2]));

    let keys: Vec<u8> = join(&[&le32(0x100), &le32(0x61)]);
    assert_eq!(
        MapRef::<char, u8>::validate(&map_bytes(&keys, &[2, 1])),
        Err(Error::InvalidMap)
    );
}

#[test]
fn floats_by_number_with_the_nan_last() {
    let value: KeyOrder = empty().with_floats(BTreeMap::from([
        (Float32::new(f32::NAN), 4),
        (Float32::new(1.0), 3),
        (Float32::new(0.0), 2),
        (Float32::new(-1.0), 1),
    ]));
    let float = |value: f32| -> [u8; 4] { value.to_le_bytes() };
    let keys: Vec<u8> = join(&[&float(-1.0), &float(0.0), &float(1.0), &le32(0x7FC0_0000)]);
    check_key_order(&value, 2, &map_bytes(&keys, &[1, 2, 3, 4]));

    // the keys in the order of their bytes, and the NaN first
    let keys: Vec<u8> = join(&[&float(0.0), &float(1.0), &float(-1.0)]);
    assert_eq!(
        MapRef::<Float32, u8>::validate(&map_bytes(&keys, &[2, 3, 1])),
        Err(Error::InvalidMap)
    );
    let keys: Vec<u8> = join(&[&le32(0x7FC0_0000), &float(1.0)]);
    assert_eq!(
        MapRef::<Float32, u8>::validate(&map_bytes(&keys, &[4, 3])),
        Err(Error::InvalidMap)
    );
}

#[test]
fn dates_by_number() {
    let value: KeyOrder =
        empty().with_dates(BTreeMap::from([(Date::new(-1), 1), (Date::new(1), 2)]));
    let keys: Vec<u8> = join(&[&(-1i32).to_le_bytes(), &1i32.to_le_bytes()]);
    check_key_order(&value, 3, &map_bytes(&keys, &[1, 2]));

    let keys: Vec<u8> = join(&[&1i32.to_le_bytes(), &(-1i32).to_le_bytes()]);
    assert_eq!(
        MapRef::<Date, u8>::validate(&map_bytes(&keys, &[2, 1])),
        Err(Error::InvalidMap)
    );
}

#[test]
fn ids_by_bytes() {
    let value: KeyOrder = empty().with_ids(BTreeMap::from([(uuid(), 2), (Uuid::nil(), 1)]));
    let keys: Vec<u8> = join(&[&[0; 16], &UUID_BYTES]);
    check_key_order(&value, 4, &map_bytes(&keys, &[1, 2]));

    let keys: Vec<u8> = join(&[&UUID_BYTES, &[0; 16]]);
    assert_eq!(
        MapRef::<Uuid, u8>::validate(&map_bytes(&keys, &[2, 1])),
        Err(Error::InvalidMap)
    );
}

#[test]
fn lists_by_elements() {
    // a list comes after the lists it extends
    let value: KeyOrder = empty().with_lists(BTreeMap::from([
        (vec![2], 3),
        (vec![1, 2], 2),
        (vec![1], 1),
    ]));
    let keys: Vec<u8> = list_bytes(&[&[1], &[1, 2], &[2]]);
    check_key_order(&value, 5, &map_bytes(&keys, &[1, 2, 3]));

    let keys: Vec<u8> = list_bytes(&[&[1, 2], &[1]]);
    assert_eq!(
        MapRef::<Vec<u8>, u8>::validate(&map_bytes(&keys, &[2, 1])),
        Err(Error::InvalidMap)
    );
}

#[test]
fn arrays_by_elements() {
    let value: KeyOrder = empty().with_arrays(BTreeMap::from([([256, 0], 2), ([1, 0], 1)]));
    let keys: Vec<u8> = join(&[&le16(1), &le16(0), &le16(256), &le16(0)]);
    check_key_order(&value, 6, &map_bytes(&keys, &[1, 2]));

    // the keys in the order of their bytes
    let keys: Vec<u8> = join(&[&le16(256), &le16(0), &le16(1), &le16(0)]);
    assert_eq!(
        MapRef::<[u16; 2], u8>::validate(&map_bytes(&keys, &[2, 1])),
        Err(Error::InvalidMap)
    );
}

#[test]
fn maps_by_entries() {
    // a map comes after the maps it extends, and each entry is a key then its value
    let value: KeyOrder = empty().with_maps(BTreeMap::from([
        (BTreeMap::from([(2, 0)]), 4),
        (BTreeMap::from([(1, 2)]), 3),
        (BTreeMap::from([(1, 1), (2, 0)]), 2),
        (BTreeMap::from([(1, 1)]), 1),
    ]));
    let one: Vec<u8> = map_bytes(&[1], &[1]);
    let both: Vec<u8> = map_bytes(&[1, 2], &[1, 0]);
    let two: Vec<u8> = map_bytes(&[1], &[2]);
    let three: Vec<u8> = map_bytes(&[2], &[0]);
    let keys: Vec<u8> = list_bytes(&[&one, &both, &two, &three]);
    check_key_order(&value, 7, &map_bytes(&keys, &[1, 2, 3, 4]));

    // the keys in the order of their bytes
    let keys: Vec<u8> = list_bytes(&[&two, &both]);
    assert_eq!(
        MapRef::<BTreeMap<u8, u8>, u8>::validate(&map_bytes(&keys, &[3, 2])),
        Err(Error::InvalidMap)
    );
}

#[test]
fn pairs_by_fields() {
    // an absent field comes before a present one: [first][second][bits: first]
    let value: KeyOrder = empty().with_pairs(BTreeMap::from([
        (Pair::new(Some(1), 1), 4),
        (Pair::new(Some(1), 0), 3),
        (Pair::new(Some(0), 0), 2),
        (Pair::new(None, 5), 1),
    ]));
    let keys: Vec<u8> = join(&[&[0, 5, 0, 0], &[0, 0, 0, 1], &[1, 0, 0, 1], &[1, 1, 0, 1]]);
    check_key_order(&value, 8, &map_bytes(&keys, &[1, 2, 3, 4]));

    // the keys in the order of their bytes
    let keys: Vec<u8> = join(&[&[0, 0, 0, 1], &[0, 5, 0, 0]]);
    assert_eq!(
        MapRef::<Pair, u8>::validate(&map_bytes(&keys, &[2, 1])),
        Err(Error::InvalidMap)
    );
}

#[test]
fn labeled_by_fields() {
    // a struct with a message field is ordered by its fields, though its bytes start with
    // `number`
    let value: KeyOrder =
        empty().with_labeled(BTreeMap::from([(labeled("b", 1), 2), (labeled("a", 2), 1)]));
    let keys: Vec<u8> = list_bytes(&[&labeled_bytes("a", 2), &labeled_bytes("b", 1)]);
    check_key_order(&value, 9, &map_bytes(&keys, &[1, 2]));

    // the keys in the order of their bytes
    let keys: Vec<u8> = list_bytes(&[&labeled_bytes("b", 1), &labeled_bytes("a", 2)]);
    assert_eq!(
        MapRef::<Labeled, u8>::validate(&map_bytes(&keys, &[2, 1])),
        Err(Error::InvalidMap)
    );
}

#[test]
fn compare_read_keys() {
    // a struct is compared to a read struct, and two read structs to each other, a field at a time
    // without decoding them, in the order of the struct
    let pairs: Vec<Pair> = vec![
        Pair::new(None, 0),
        Pair::new(None, 1),
        Pair::new(Some(0), 0),
        Pair::new(Some(1), 0),
        Pair::new(Some(1), 256),
    ];
    let encoded: Vec<Vec<u8>> = pairs.iter().map(|pair: &Pair| encode!(pair)).collect();
    for (i, (a, a_bytes)) in pairs.iter().zip(&encoded).enumerate() {
        let a_ref: PairRef<'_> = PairRef::new(a_bytes.as_slice()).unwrap();
        for (j, (b, b_bytes)) in pairs.iter().zip(&encoded).enumerate() {
            let b_ref: PairRef<'_> = PairRef::new(b_bytes.as_slice()).unwrap();
            assert_eq!(a.cmp(b), i.cmp(&j), "{a:?} {b:?}");
            assert_eq!(Pair::cmp_refs(a_ref, b_ref), a.cmp(b), "{a:?} {b:?}");
            assert_eq!(a.cmp_element(b_ref), a.cmp(b), "{a:?} {b:?}");
        }
    }

    let labels: Vec<Labeled> = vec![
        Labeled::new(Label::default(), 1),
        Labeled::new(Label::default().with_text(Some("a".to_string())), 0),
        Labeled::new(Label::default().with_text(Some("b".to_string())), 0),
        Labeled::new(Label::default().with_text(Some("b".to_string())), 2),
    ];
    let encoded: Vec<Vec<u8>> = labels
        .iter()
        .map(|label: &Labeled| encode!(label))
        .collect();
    for (a, a_bytes) in labels.iter().zip(&encoded) {
        let a_ref: LabeledRef<'_> = LabeledRef::new(a_bytes.as_slice()).unwrap();
        for (b, b_bytes) in labels.iter().zip(&encoded) {
            let b_ref: LabeledRef<'_> = LabeledRef::new(b_bytes.as_slice()).unwrap();
            assert_eq!(Labeled::cmp_refs(a_ref, b_ref), a.cmp(b), "{a:?} {b:?}");
            assert_eq!(a.cmp_element(b_ref), a.cmp(b), "{a:?} {b:?}");
        }
    }
}
