#[macro_use]
mod support;

use proto_packet_test::structs::types::{
    SpecialTypes, SpecialTypesBuf, SpecialTypesRef, SpecialTypesView,
};
use support::{UUID_BYTES, join, s, uuid};

#[test]
fn forms() {
    // [one][two]
    for text in ["", "ab"] {
        let value: SpecialTypes = SpecialTypes::new(uuid(), s(text));
        let bytes: Vec<u8> = check_forms!(
            &value,
            SpecialTypes,
            SpecialTypesRef,
            SpecialTypesBuf,
            SpecialTypesView
        );
        assert_eq!(bytes, join(&[&UUID_BYTES, text.as_bytes()]));
    }
}
