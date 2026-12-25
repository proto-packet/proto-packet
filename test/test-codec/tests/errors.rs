use proto_packet_codec::CodecError;
use proto_packet_test_codec::{codec, from_hex, type_tag};

/// Gets the error of the `hex` of a value of the type with the `text`.
fn decode_error(text: &str, hex: &str) -> String {
    let result: Result<String, CodecError> =
        codec().decode(&type_tag(text), from_hex(hex).as_slice());
    result.expect_err(text).to_string()
}

/// Gets the place of the error of the `json` of a value of the type with the `text`.
fn encode_place(text: &str, json: &str) -> String {
    let result: Result<Vec<u8>, CodecError> = codec().encode(&type_tag(text), json);
    result.expect_err(text).place().to_string()
}

#[test]
fn decode_errors_have_a_place() {
    let cases: [(&str, &str, &str); 11] = [
        ("u16", "01", "expected at least 2 bytes, got 1"),
        ("[]enums.colors.Color", "0100 0000", "`[1]`: invalid enum"),
        (
            "map<u8, char>",
            "06000000 0102 61000000 ffffffff",
            "`[1]`: invalid char",
        ),
        ("map<u8, u8>", "06000000 0202 6100", "invalid map"),
        ("set<u8>", "0202", "invalid set"),
        (
            "structs.nested.Point",
            "0102",
            "expected at least 8 bytes, got 2",
        ),
        (
            "boxing.BoxedMessage",
            "0000 0100000000000000 01",
            "`one`: expected at least 8 bytes, got 1",
        ),
        (
            "variants.shapes.Shape",
            "0100 01",
            "`Circle`: expected at least 4 bytes, got 1",
        ),
        (
            "[]variants.shapes.Shape",
            "02000000 0a000000 0100 01000000 0400",
            "`[1].Flag`: expected at least 1 bytes, got 0",
        ),
        (
            "option<enums.colors.Color>",
            "00",
            "expected at least 2 bytes, got 1",
        ),
        ("option<variants.shapes.Shape>", "0000", "invalid variant"),
    ];
    for (text, hex, expected) in cases {
        assert_eq!(decode_error(text, hex), expected, "{text}");
    }
}

#[test]
fn encode_errors_have_a_place() {
    assert_eq!(encode_place("u16", "\"a\""), "");
    assert_eq!(encode_place("[]u16", "[1,2,\"a\"]"), "[2]");
    assert_eq!(encode_place("map<u8, bool>", "{\"1\":true,\"2\":2}"), "[1]");
    assert_eq!(
        encode_place("map<u8, bool>", "{\"1\":true,\"a\":true}"),
        "[1]"
    );
    assert_eq!(
        encode_place("structs.nested.Point", "{\"x\":1,\"y\":-1}"),
        "y"
    );
    assert_eq!(
        encode_place("[]structs.nested.Point", "[[1,2],{\"x\":1,\"y\":-1}]"),
        "[1].y"
    );
    assert_eq!(
        encode_place("boxing.BoxedMessage", "{\"one\":{\"x\":1,\"y\":\"\"}}"),
        "one.y"
    );
    assert_eq!(encode_place("boxing.BoxedMessage", "{\"1\":\"AQ==\"}"), "1");
    assert_eq!(
        encode_place("variants.shapes.Shape", "{\"Circle\":-1}"),
        "Circle"
    );
    assert_eq!(
        encode_place("[]variants.shapes.Shape", "[{\"Other\":-1}]"),
        "[0]"
    );
}
