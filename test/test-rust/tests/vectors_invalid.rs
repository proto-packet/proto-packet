use proto_packet::Error;
use proto_packet_test::numbers::big_ints::BigIntCaseRef;
use proto_packet_test::numbers::fixed::FixedCaseRef;
use proto_packet_test::numbers::floats::FloatCaseRef;

/// The invalid test vectors, which every language's reader rejects.
///
/// # Note
/// - A vector is a line of JSON with the schema name of the type, the hex of the bytes and the
///   error.
/// - The vectors are written by hand, since no writer can make them.
const VECTORS: &str = include_str!("../../vectors/invalid.jsonl");

/// Gets the bytes of the `hex`.
fn from_hex(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|index: usize| u8::from_str_radix(&hex[index..index + 2], 16).unwrap())
        .collect()
}

/// Validates the `bytes` as the type with the `schema_name`.
fn validate(schema_name: &str, bytes: &[u8]) -> Result<(), Error> {
    match schema_name {
        "numbers.floats.FloatCase" => FloatCaseRef::validate(bytes),
        "numbers.fixed.FixedCase" => FixedCaseRef::validate(bytes),
        "numbers.big_ints.BigIntCase" => BigIntCaseRef::validate(bytes),
        _ => panic!("no type for the vector: {schema_name}"),
    }
}

#[test]
fn invalid_vectors() {
    for line in VECTORS.lines() {
        let vector: serde_json::Value = serde_json::from_str(line).unwrap();
        let schema_name: &str = vector["type"].as_str().unwrap();
        let bytes: Vec<u8> = from_hex(vector["hex"].as_str().unwrap());
        let error: String = format!("{:?}", validate(schema_name, &bytes).unwrap_err());
        assert_eq!(error, vector["error"].as_str().unwrap(), "{line}");
    }
}
