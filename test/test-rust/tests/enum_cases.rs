use proto_packet::io::ListRef;
use proto_packet::support::write_value_unchecked;
use proto_packet_test::enums::cases::{FormNames, ManyCases, NoCases, OneCase};
use std::num::NonZeroU16;

/// Gets the `NonZeroU16` of the `tag_number`.
fn tag(tag_number: u16) -> NonZeroU16 {
    NonZeroU16::new(tag_number).unwrap()
}

#[test]
fn tag_numbers() {
    let test_cases: &[(ManyCases, u16)] = &[
        (ManyCases::One, 1),
        (ManyCases::Two, 2),
        (ManyCases::Three, 3),
    ];
    for (case, tag_number) in test_cases {
        assert_eq!(case.tag_number().get(), *tag_number, "{case:?}");
        assert_eq!(
            ManyCases::from_tag_number(tag(*tag_number)),
            *case,
            "{case:?}"
        );
    }
    assert_eq!(OneCase::from_tag_number(tag(1)), OneCase::One);
}

#[test]
fn unrecognized_cases() {
    // a tag number without a case keeps the tag number
    let case: ManyCases = ManyCases::from_tag_number(tag(9));
    assert_eq!(case.tag_number().get(), 9);
    assert_ne!(case, ManyCases::One);
    assert_eq!(NoCases::from_tag_number(tag(1)).tag_number().get(), 1);

    assert_eq!(ManyCases::from_tag_number(tag(2)), ManyCases::Two);
}

#[test]
fn order() {
    // enums are ordered by their tag numbers
    assert!(ManyCases::One < ManyCases::Two);
    assert!(ManyCases::Three < ManyCases::from_tag_number(tag(4)));
}

#[test]
fn form_names() {
    // cases named like the ref and the view of a type are elements like any other case
    let cases: [FormNames; 2] = [FormNames::View, FormNames::Ref];
    let mut bytes: Vec<u8> = vec![0; 4];
    let end: usize = unsafe { write_value_unchecked(cases.as_slice(), bytes.as_mut_slice(), 0) };
    assert_eq!((end, bytes.as_slice()), (4, [2, 0, 1, 0].as_slice()));
    let list: ListRef<'_, FormNames> = ListRef::new(bytes.as_slice()).unwrap();
    assert_eq!(list.decode(), cases);
}
