use proto_packet_codec::CodecError;
use proto_packet_test_codec::{codec, to_hex, type_tag};

/// Encodes the `json` of a value of the type with the `text` to its hex.
fn encode(text: &str, json: &str) -> Result<String, CodecError> {
    codec()
        .encode(&type_tag(text), json)
        .map(|bytes: Vec<u8>| to_hex(bytes.as_slice()))
}

/// Checks that each JSON of `others` is the same value as the `json`.
fn assert_same(text: &str, json: &str, others: &[&str]) {
    let expected: Result<String, CodecError> = encode(text, json);
    assert!(expected.is_ok(), "{text}: {json}: {expected:?}");
    for other in others {
        assert_eq!(encode(text, other), expected, "{text}: {other}");
    }
}

/// Checks that each JSON is not a value of the type with the `text`.
fn assert_invalid(text: &str, invalid: &[&str]) {
    for json in invalid {
        let result: Result<String, CodecError> = encode(text, json);
        assert!(result.is_err(), "{text}: {json}: {result:?}");
    }
}

#[test]
fn integers() {
    assert_same("u64", "\"7\"", &["7", " 7 "]);
    assert_invalid("u8", &["256", "-1", "7.5", "null", "[]", "7 7", ""]);
}

#[test]
fn fixed() {
    assert_same("fixed<4, 2>", "\"1.20\"", &["\"1.2\"", "\"01.2\""]);
    assert_same("fixed<4, 2>", "\"7.00\"", &["7", "\"7\"", "\"7.0\""]);
    assert_same("fixed<4, 2>", "\"-0.05\"", &["\"-00.05\""]);
    assert_same("fixed<4, 2>", "\"-7.00\"", &["-7"]);
    assert_same("fixed<4, 2>", "\"0.00\"", &["0", "\"-0\""]);
    assert_same("fixed<4, 0>", "\"1234\"", &["1234"]);
    assert_same(
        "fixed<38, 38>",
        "\"0.1\"",
        &[&format!("\"0.1{}\"", "0".repeat(37))],
    );
    assert_invalid(
        "fixed<4, 2>",
        &[
            "100",
            "-100",
            "\"100\"",
            "1.5",
            "\"1.234\"",
            "\".5\"",
            "\"1.\"",
            "\"+1\"",
            "\"--1\"",
            "\"1e2\"",
            "\"\"",
            "\"-\"",
            "\" 1\"",
        ],
    );
}

#[test]
fn bytes() {
    assert_eq!(encode("[]u8", "\"AQI=\""), Ok("0102".to_string()));
    assert_eq!(encode("[2]u8", "\"AQI=\""), Ok("0102".to_string()));
    assert_same("set<u8>", "[1,2]", &["[2,1]"]);
    assert_invalid("[]u8", &["[1,2]", "\"AQI\"", "\"A\"", "null"]);
    assert_invalid("[2]u8", &["[1,2]", "\"AQ==\"", "\"AQID\""]);
}

#[test]
fn collections() {
    assert_same("set<string>", "[\"a\",\"b\"]", &["[\"b\",\"a\"]"]);
    assert_invalid("set<string>", &["[\"a\",\"a\"]", "{}", "\"a\""]);
    assert_same(
        "map<u8, bool>",
        "{\"1\":true,\"2\":false}",
        &["{\"2\":false,\"1\":true}"],
    );
    assert_invalid(
        "map<u8, bool>",
        &["{\"1\":true,\"1\":true}", "[[1,true]]", "{\"a\":true}"],
    );
    assert_same(
        "map<[]u16, bool>",
        "[[[1],true],[[2],false]]",
        &["[[[2],false],[[1],true]]"],
    );
    assert_invalid(
        "map<[]u16, bool>",
        &["[[[1],true],[[1],true]]", "[[[1]]]", "[[[1],true,1]]", "{}"],
    );
    assert_invalid("[2]u16", &["[1]", "[1,2,3]", "{}", "\"\""]);
    assert_same(
        "[]option<bool>",
        "[true,null,false]",
        &["[ true , null , false ]"],
    );
}

#[test]
fn options() {
    assert_eq!(encode("option<u8>", "null"), Ok("0000".to_string()));
    assert_eq!(encode("option<u8>", "1"), Ok("0101".to_string()));
    assert_eq!(encode("option<string>", "null"), Ok("00".to_string()));
    assert_eq!(encode("option<option<u8>>", "[]"), Ok("000000".to_string()));
    assert_eq!(
        encode("option<option<u8>>", "[null]"),
        Ok("010000".to_string())
    );
    assert_eq!(
        encode("option<option<u8>>", "[1]"),
        Ok("010101".to_string())
    );
    assert_invalid("option<option<u8>>", &["null", "1", "[1,2]"]);
    assert_eq!(
        encode("option<enums.colors.Color>", "null"),
        Ok("0000".to_string())
    );
    assert_eq!(
        encode("option<variants.shapes.Shape>", "null"),
        Ok(String::default())
    );
}

#[test]
fn enums() {
    assert_same("enums.colors.Color", "\"Red\"", &["1", "\"1\""]);
    assert_same("enums.colors.Color", "65535", &["\"65535\""]);
    assert_invalid(
        "enums.colors.Color",
        &[
            "0",
            "\"0\"",
            "\"01\"",
            "65536",
            "-1",
            "\"red\"",
            "null",
            "{\"Red\":null}",
        ],
    );
}

#[test]
fn structs() {
    let point: &str = "structs.nested.Point";
    assert_same(
        point,
        "{\"x\":1,\"y\":2}",
        &[
            "{\"y\":2,\"x\":1}",
            "[1,2]",
            "{\"x\":1,\"z\":{\"a\":[]},\"y\":2}",
        ],
    );
    assert_invalid(
        point,
        &[
            "{\"x\":1}",
            "{\"x\":1,\"y\":null}",
            "{\"x\":1,\"y\":2,\"y\":2}",
            "[1]",
            "[1,2,3]",
            "null",
            "\"x\"",
        ],
    );
}

#[test]
fn messages() {
    let message: &str = "boxing.BoxedMessage";
    assert_same(
        message,
        "{\"one\":{\"x\":1,\"y\":2}}",
        &[
            "{\"1\":\"AQAAAAIAAAA=\"}",
            "{\"one\":{\"x\":1,\"y\":2},\"two\":null}",
            "{\"other\":7,\"one\":[1,2]}",
        ],
    );
    assert_same(
        message,
        "{\"7\":\"AQ==\"}",
        &["{\"skipped\":[1],\"7\":\"AQ==\"}"],
    );
    assert_same(
        message,
        "{}",
        &["{\"one\":null}", "{\"0\":1,\"01\":1,\"65536\":1}"],
    );
    assert_invalid(
        message,
        &[
            "{\"one\":[1,2],\"1\":\"AQAAAAIAAAA=\"}",
            "{\"one\":null,\"one\":null}",
            "{\"1\":\"AQAAAA==\"}",
            "{\"7\":null}",
            "{\"7\":\"A\"}",
            "{\"7\":[1]}",
            "[]",
            "null",
        ],
    );
}

#[test]
fn variants() {
    let value: &str = "variants.empty_cases.Value";
    assert_same(value, "\"None\"", &["{\"None\":null}", "{\"1\":\"\"}"]);
    assert_same(value, "{\"Number\":7}", &["{\"2\":\"BwAAAA==\"}"]);
    assert_same(value, "{\"9\":\"AQ==\"}", &[" { \"9\" : \"AQ==\" } "]);
    assert_invalid(
        value,
        &[
            "{}",
            "\"Number\"",
            "\"1\"",
            "\"Other\"",
            "{\"None\":1}",
            "{\"1\":\"AQ==\"}",
            "{\"2\":\"BwAA\"}",
            "{\"Other\":1}",
            "{\"0\":\"\"}",
            "{\"Number\":7,\"None\":null}",
            "[]",
            "null",
            "1",
        ],
    );
}
