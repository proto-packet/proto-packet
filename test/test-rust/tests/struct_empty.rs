#[macro_use]
mod support;

use proto_packet_test::structs::empty::{Empty, EmptyBuf, EmptyRef, EmptyView};

#[test]
fn forms() {
    let bytes: Vec<u8> = check_forms!(&Empty::new(), Empty, EmptyRef, EmptyBuf, EmptyView);
    assert!(bytes.is_empty());
}

#[test]
fn validation() {
    let test_cases: &[(&[u8], bool)] = &[(&[], true), (&[0], false), (&[0, 0], false)];

    for (bytes, is_valid) in test_cases {
        assert_eq!(EmptyRef::new(bytes).is_ok(), *is_valid, "bytes: {bytes:?}");
        assert_eq!(
            EmptyBuf::new(bytes.to_vec()).is_ok(),
            *is_valid,
            "bytes: {bytes:?}"
        );
    }
    assert!(encode!(&Empty::new()).is_empty());
}
