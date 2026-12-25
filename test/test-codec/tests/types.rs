use proto_packet_codec::CodecError;
use proto_packet_test_codec::{codec, from_hex, type_tag};

/// Gets the message of the error of the type tag with the `text`.
fn type_error(text: &str) -> String {
    let error: CodecError = codec().type_tag(text).expect_err(text);
    assert_eq!(error.place(), "");
    error.to_string()
}

/// Decodes the `hex` of a value of the type with the `text`.
fn decode(text: &str, hex: &str) -> String {
    codec()
        .decode(&type_tag(text), from_hex(hex).as_slice())
        .unwrap_or_else(|error: CodecError| panic!("{text}: {error}"))
}

#[test]
fn decodes_any_type() {
    assert_eq!(decode("u8", "07"), "7");
    assert_eq!(decode("string", "6869"), "\"hi\"");
    assert_eq!(decode("[]u16", "01000200"), "[1,2]");
    assert_eq!(decode("[2]u16", "01000200"), "[1,2]");
    assert_eq!(decode("set<u16>", "01000200"), "[1,2]");
    assert_eq!(decode("option<u16>", "010200"), "2");
    assert_eq!(decode("option<u16>", "000000"), "null");
    assert_eq!(decode("option<enums.colors.Color>", "0000"), "null");
    assert_eq!(decode("option<variants.shapes.Shape>", ""), "null");
    assert_eq!(decode("fixed<4, 2>", "7b00000000000000"), "\"1.23\"");
    assert_eq!(decode("map<u8, bool>", "050000000701"), "{\"7\":true}");
    assert_eq!(decode("[]enums.colors.Color", "0100"), "[\"Red\"]");
}

#[test]
fn skips_spaces_and_comments() {
    let expected = type_tag("map<u8, []structs.nested.Point>");
    assert_eq!(
        type_tag(" map < u8 , [ ] structs.nested.Point > "),
        expected
    );
}

#[test]
fn suggests_the_types_with_the_name() {
    assert_eq!(
        type_error("Point"),
        "unknown type `Point`, did you mean `boxing.Point` or `structs.nested.Point`?"
    );
    assert_eq!(
        type_error("[]shapes.ShapeTwo"),
        "unknown type `shapes.ShapeTwo`, did you mean `variants.shapes.ShapeTwo`?"
    );
    assert_eq!(type_error("Nothing"), "unknown type `Nothing`");
    assert_eq!(type_error("u33"), "unknown type `u33`, did you mean `u32`?");
}

#[test]
fn rejects_what_is_not_a_type() {
    assert_eq!(
        type_error("u8 u8"),
        "expected the end of the type, found `u8`"
    );
    assert_eq!(
        type_error("services.Greeter"),
        "a service has no values, found `services.Greeter`"
    );
    for text in ["", "[", "[]", "[0]u8", "map<u8>", "box u8", "fixed<2, 3>"] {
        assert!(!type_error(text).is_empty(), "{text}");
    }
}
