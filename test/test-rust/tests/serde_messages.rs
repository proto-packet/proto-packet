#[macro_use]
mod support;

use proto_packet::types::Float32;
use proto_packet_test::boxing::{BoxedMessage, Point as BoxPoint, Tree};
use proto_packet_test::messages::empty::Empty;
use proto_packet_test::messages::optional_fields::GeneralFields;
use proto_packet_test::messages::versions::{VersionOne, VersionTwo};
use support::{check_serde, from_json, json, yaml};

/// Creates a `VersionTwo` with every field.
fn version_two() -> VersionTwo {
    VersionTwo::default()
        .with_is_new(Some(true))
        .with_id(Some(7))
        .with_score(Some(Float32::new(1.5)))
        .with_name(Some("Ada".to_string()))
        .with_notes(Some(vec!["a".to_string(), "b".to_string()]))
}

#[test]
fn fields() {
    // a message is a map of the fields it has, by name
    let value: VersionTwo = version_two();
    assert_eq!(
        check_serde(&value),
        r#"{"is_new":true,"id":7,"score":1.5,"name":"Ada","notes":["a","b"]}"#
    );
    assert_eq!(
        check_serde(&VersionTwo::default().with_name(Some("Ada".to_string()))),
        r#"{"name":"Ada"}"#
    );
    assert_eq!(check_serde(&VersionTwo::default()), "{}");
    assert_eq!(check_serde(&Empty::default()), "{}");
    assert_eq!(
        yaml(
            &VersionOne::default()
                .with_id(Some(1))
                .with_name(Some("Ada".to_string()))
        ),
        "id: 1\nname: Ada\n"
    );

    // a `null` field is absent, and a field can't be repeated
    assert_eq!(
        from_json::<VersionTwo>(r#"{"id":null,"name":"Ada"}"#).unwrap(),
        VersionTwo::default().with_name(Some("Ada".to_string()))
    );
    assert!(from_json::<VersionTwo>(r#"{"id":1,"id":2}"#).is_err());
}

#[test]
fn unknown_names() {
    // a reader skips a name it doesn't know
    let json: String = json(&version_two());
    assert_eq!(
        from_json::<VersionOne>(&json).unwrap(),
        VersionOne::default()
            .with_id(Some(7))
            .with_name(Some("Ada".to_string()))
    );
}

#[test]
fn binary_formats() {
    // in a binary format a message is its encoding, so a reader keeps the fields it doesn't know
    let two: VersionTwo = version_two();
    let bytes: Vec<u8> = postcard::to_stdvec(&two).unwrap();
    let one: VersionOne = postcard::from_bytes(&bytes).unwrap();
    assert_eq!(one, VersionOne::decode_from_slice(&encode!(&two)).unwrap());
    assert_eq!(postcard::to_stdvec(&one).unwrap(), bytes);
    assert_eq!(postcard::from_bytes::<VersionTwo>(&bytes).unwrap(), two);

    // the encoding is checked, as it is when it is decoded
    let mut invalid: Vec<u8> = bytes.clone();
    *invalid.last_mut().unwrap() = 0xFF;
    assert!(postcard::from_bytes::<VersionTwo>(&invalid).is_err());
}

#[test]
fn unknown_fields() {
    // a field the message doesn't know is the text of its tag number and its encoded bytes:
    // `notes` is [count: 2][end: 5][a][b], since the end counts from the end list
    let bytes: Vec<u8> = encode!(&version_two());
    let one: VersionOne = VersionOne::decode_from_slice(&bytes).unwrap();
    let json: String = check_serde(&one);
    assert_eq!(
        json,
        r#"{"id":7,"name":"Ada","1":"AQ==","3":"AADAPw==","5":"AgAAAAUAAABhYg=="}"#
    );

    // the fields are written back unchanged
    let read: VersionOne = from_json(&json).unwrap();
    assert_eq!(encode!(&read), bytes);

    // a reader that knows a field decodes it
    assert_eq!(from_json::<VersionTwo>(&json).unwrap(), version_two());

    let test_cases: &[(&str, bool)] = &[
        (r#"{"1":"AQ=="}"#, true),
        (r#"{"1":"Ag=="}"#, false),
        (r#"{"2":"BwAAAA=="}"#, true),
        (r#"{"2":"BwAA"}"#, false),
        (r#"{"2":"BwAAAA==","id":7}"#, false),
        (r#"{"9":"AQ==","9":"AQ=="}"#, false),
        (r#"{"9":5}"#, false),
        (r#"{"09":5}"#, true),
        (r#"{"65536":5}"#, true),
    ];
    for (json, is_valid) in test_cases {
        assert_eq!(
            from_json::<VersionTwo>(json).is_ok(),
            *is_valid,
            "json: {json}"
        );
    }
}

#[test]
fn optional_values() {
    // a field of an optional type is `null` when it is present without a value
    let value: GeneralFields = GeneralFields::default()
        .with_one(Some(None))
        .with_four(Some(Some("text".to_string())));
    assert_eq!(check_serde(&value), r#"{"one":null,"four":"text"}"#);
    assert_eq!(
        from_json::<GeneralFields>(r#"{"one":null}"#).unwrap(),
        GeneralFields::default().with_one(Some(None))
    );
}

#[test]
fn boxed() {
    let value: BoxedMessage = BoxedMessage::default()
        .with_one(Some(Box::new(BoxPoint::new(1, 2))))
        .with_two(Some(Box::new([3, 4])))
        .with_three(Some(Box::new(None)));
    assert_eq!(
        check_serde(&value),
        r#"{"one":{"x":1,"y":2},"two":"AwQ=","three":null}"#
    );

    let leaf: Tree = Tree::default().with_value(Some(2));
    let tree: Tree = Tree::default()
        .with_value(Some(1))
        .with_left(Some(Box::new(leaf.clone())))
        .with_right(Some(Box::new(leaf)));
    assert_eq!(
        check_serde(&tree),
        r#"{"value":1,"left":{"value":2},"right":{"value":2}}"#
    );

    // a boxed field the writer didn't know is decoded into its box: a message without fields
    // keeps each field as its encoded bytes
    let bytes: Vec<u8> = encode!(&tree);
    let json: String = check_serde(&Empty::decode_from_slice(&bytes).unwrap());
    assert!(json.starts_with(r#"{"1":"AQAAAA==","2":""#), "{json}");
    assert_eq!(from_json::<Tree>(&json).unwrap(), tree);
}

#[test]
fn duplicate_null_and_many_unknown_fields() {
    // Repeating a field with `null` by name or tag number is rejected.
    for json in [
        r#"{"id":1,"id":null}"#,
        r#"{"id":null,"id":1}"#,
        r#"{"id":null,"id":null}"#,
        r#"{"id":null,"2":"BwAAAA=="}"#,
        r#"{"2":"BwAAAA==","id":null}"#,
    ] {
        assert!(from_json::<VersionTwo>(json).is_err(), "json: {json}");
    }

    // Many reverse-ordered unknown fields sort in O(N log N) and preserve binary order.
    let count: u16 = if cfg!(miri) { 64 } else { 2_000 };
    let entries: Vec<String> = (11..11 + count)
        .rev()
        .map(|tag: u16| format!(r#""{tag}":"AQ==""#))
        .collect();
    let json: String = format!("{{{}}}", entries.join(","));
    let decoded: VersionTwo = from_json(&json).unwrap();
    let reserialized: String = support::json(&decoded);
    assert!(
        reserialized.starts_with(r#"{"11":"AQ==","12":"AQ==","13":"AQ==""#),
        "reserialized: {}",
        &reserialized[..reserialized.len().min(80)]
    );
    let bytes: Vec<u8> = encode!(&decoded);
    assert_eq!(VersionTwo::decode_from_slice(&bytes).unwrap(), decoded);

    // Duplicate unknown tag among many tags is still rejected.
    let mut dup_entries: Vec<String> = entries;
    dup_entries.push(r#""15":"AQ==""#.to_string());
    let dup_json: String = format!("{{{}}}", dup_entries.join(","));
    assert!(from_json::<VersionTwo>(&dup_json).is_err());
}
