#[macro_use]
mod support;

use proto_packet::io::Element;
use proto_packet_test::structs::optional_values::{
    Color, OptionalValues, OptionalValuesBuf, OptionalValuesRef, OptionalValuesView, Shape,
};
use std::collections::BTreeMap;

/// Creates an `OptionalValues` with every kind of value.
fn values() -> OptionalValues {
    OptionalValues::new(
        vec![Some(1), None, Some(u32::MAX)],
        [None, Some(String::default()), Some("ab".to_string())],
        BTreeMap::from([
            (None, Some("none".to_string())),
            (Some(0), None),
            (Some(5), Some(String::default())),
        ]),
        Some(None),
        Some(Some(String::default())),
        vec![None, Some(Color::Red)],
        vec![Some(Shape::Circle(1)), None],
        [Some(false), None],
    )
}

/// Creates an `OptionalValues` with no values.
fn empty() -> OptionalValues {
    OptionalValues::new(
        Vec::default(),
        [None, None, None],
        BTreeMap::default(),
        None,
        None,
        Vec::default(),
        Vec::default(),
        [None, None],
    )
}

/// Encodes the `value` as an element.
fn element_bytes<T>(value: &T) -> Vec<u8>
where
    T: Element,
{
    let mut bytes: Vec<u8> = vec![0; value.element_len().unwrap()];
    assert_eq!(
        unsafe { value.encode_element_unchecked(&mut bytes) },
        bytes.len()
    );
    bytes
}

#[test]
fn optional_values() {
    for value in [values(), empty(), empty().with_four(Some(Some(3)))] {
        check_forms!(
            &value,
            OptionalValues,
            OptionalValuesRef,
            OptionalValuesBuf,
            OptionalValuesView
        );
    }

    // the getters of the ref read the optional values in place
    let value: OptionalValues = values();
    let bytes: Vec<u8> = encode!(&value);
    let encoded: OptionalValuesRef<'_> = OptionalValuesRef::new(&bytes).unwrap();
    assert_eq!(encoded.four(), Some(None));
    assert_eq!(encoded.five(), Some(Some("")));
    assert_eq!(encoded.one().decode(), *value.one());
    assert_eq!(encoded.three().decode(), *value.three());
}

#[test]
fn optional_value_bytes() {
    // a fixed-size optional value is its presence byte & then its value, or zeros
    assert_eq!(
        element_bytes(&vec![Some(1u32), None]),
        [1, 1, 0, 0, 0, 0, 0, 0, 0, 0]
    );

    // a variable-size one is its presence byte & then its value, or only the presence byte
    assert_eq!(
        element_bytes(&[Some("a".to_string()), None]),
        [6, 0, 0, 0, 1, b'a', 0]
    );

    // an optional enum is 0 when it is absent, & an optional variant is no bytes
    assert_eq!(<Option<Color> as Element>::SIZE, Some(2));
    assert_eq!(element_bytes(&vec![None, Some(Color::Green)]), [0, 0, 2, 0]);
    assert!(element_bytes(&None::<Shape>).is_empty());

    // a presence byte must be 0 or 1, & an absent value must be zeros
    assert!(<Option<u8> as Element>::validate_element(&[2, 0]).is_err());
    assert!(<Option<u8> as Element>::validate_element(&[0, 1]).is_err());
    assert!(<Option<String> as Element>::validate_element(&[0, b'a']).is_err());
    assert!(<Option<u8> as Element>::validate_element(&[1, 9]).is_ok());

    // an absent key sorts first, in the order & in the bytes
    let keys: BTreeMap<Option<u8>, u8> = BTreeMap::from([(Some(0), 1), (None, 2)]);
    let bytes: Vec<u8> = element_bytes(&keys);
    assert!(<BTreeMap<Option<u8>, u8> as Element>::validate_element(&bytes).is_ok());
    assert_eq!(&bytes[4..8], &[0, 0, 1, 0]);
}
