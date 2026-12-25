use proto_packet_test as schema;

/// The JSON test vectors, which every language's reader reads alike.
///
/// # Note
/// - A vector is a line of JSON with the schema name of the type, the JSON text of a value and the
///   hex of its bytes. A text that isn't read has no hex, and a value without JSON has no text.
/// - The vectors are written by hand, since no writer makes most of the texts.
const VECTORS: &str = include_str!("../../vectors/json.jsonl");

/// Reads the `$json` as a `$type`, and gets the hex of its bytes.
macro_rules! read_json {
    ($type:ty, $json:expr) => {
        serde_json::from_str::<$type>($json)
            .map(|value: $type| to_hex(&value.encode_to_vec().unwrap()))
    };
}

/// Gets the hex of the `bytes`.
fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b: &u8| format!("{b:02x}")).collect()
}

/// Reads the `json` as the type with the `schema_name`, and gets the hex of its bytes.
fn read(schema_name: &str, json: &str) -> serde_json::Result<String> {
    match schema_name {
        "structs.nested.Point" => read_json!(schema::structs::nested::Point, json),
        "structs.nested.StructFields" => read_json!(schema::structs::nested::StructFields, json),
        "structs.optional_fields.GeneralFields" => {
            read_json!(schema::structs::optional_fields::GeneralFields, json)
        }
        "structs.optional_values.OptionalValues" => {
            read_json!(schema::structs::optional_values::OptionalValues, json)
        }
        "structs.empty.Empty" => read_json!(schema::structs::empty::Empty, json),
        "boxing.Node" => read_json!(schema::boxing::Node, json),
        "boxing.Tree" => read_json!(schema::boxing::Tree, json),
        "variants.cases.GeneralCases" => read_json!(schema::variants::cases::GeneralCases, json),
        "variants.cases.IntegerCases" => read_json!(schema::variants::cases::IntegerCases, json),
        "variants.cases.FloatCases" => read_json!(schema::variants::cases::FloatCases, json),
        "numbers.floats.FloatCase" => read_json!(schema::numbers::floats::FloatCase, json),
        "numbers.fixed.FixedCase" => read_json!(schema::numbers::fixed::FixedCase, json),
        "numbers.big_ints.BigIntCase" => read_json!(schema::numbers::big_ints::BigIntCase, json),
        "numbers.probabilities.ProbabilityCase" => {
            read_json!(schema::numbers::probabilities::ProbabilityCase, json)
        }
        "variants.cases.TimeCases" => read_json!(schema::variants::cases::TimeCases, json),
        "time_of_day.TimeOfDayCase" => read_json!(schema::time_of_day::TimeOfDayCase, json),
        "variants.cases.ListCases" => read_json!(schema::variants::cases::ListCases, json),
        "structs.maps.MapFields" => read_json!(schema::structs::maps::MapFields, json),
        "structs.keys.KeyOrder" => read_json!(schema::structs::keys::KeyOrder, json),
        "numbers.fixed.FixedMessage" => read_json!(schema::numbers::fixed::FixedMessage, json),
        "numbers.big_ints.BigIntMessage" => {
            read_json!(schema::numbers::big_ints::BigIntMessage, json)
        }
        "structs.sets.SetFields" => read_json!(schema::structs::sets::SetFields, json),
        "structs.lists.ListFields" => read_json!(schema::structs::lists::ListFields, json),
        "structs.arrays.ArrayFields" => read_json!(schema::structs::arrays::ArrayFields, json),
        "structs.bitsets.BitsetFields" => read_json!(schema::structs::bitsets::BitsetFields, json),
        "messages.fields.GeneralFields" => {
            read_json!(schema::messages::fields::GeneralFields, json)
        }
        "messages.optional_fields.GeneralFields" => {
            read_json!(schema::messages::optional_fields::GeneralFields, json)
        }
        "messages.fields.NamedFields" => read_json!(schema::messages::fields::NamedFields, json),
        "variants.shapes.Shape" => read_json!(schema::variants::shapes::Shape, json),
        "variants.empty_cases.Value" => read_json!(schema::variants::empty_cases::Value, json),
        "variants.optional_cases.GeneralCases" => {
            read_json!(schema::variants::optional_cases::GeneralCases, json)
        }
        "enums.fields.EnumMessage" => read_json!(schema::enums::fields::EnumMessage, json),
        _ => panic!("no type for the vector: {schema_name}"),
    }
}

/// Gets the bytes of the `hex`.
fn from_hex(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|at: usize| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
        .collect()
}

/// Writes the JSON of the `bytes` of a value of the type with the `schema_name`.
fn write(schema_name: &str, bytes: &[u8]) -> serde_json::Result<String> {
    use schema::numbers::big_ints::{BigIntCase, BigIntMessage};

    match schema_name {
        "numbers.big_ints.BigIntCase" => {
            serde_json::to_string(&BigIntCase::decode_from_slice(bytes).unwrap())
        }
        "numbers.big_ints.BigIntMessage" => {
            serde_json::to_string(&BigIntMessage::decode_from_slice(bytes).unwrap())
        }
        _ => panic!("no type for the vector: {schema_name}"),
    }
}

#[test]
fn json_vectors() {
    for line in VECTORS.lines() {
        // the longest `bigint` values take a minute under Miri
        if cfg!(miri) && line.len() > 3_000 {
            continue;
        }

        let vector: serde_json::Value = serde_json::from_str(line).unwrap();
        let schema_name: &str = vector["type"].as_str().unwrap();
        let Some(json) = vector["json"].as_str() else {
            let bytes: Vec<u8> = from_hex(vector["hex"].as_str().unwrap());
            assert!(write(schema_name, &bytes).is_err(), "{line}");
            continue;
        };
        let hex: Option<String> = read(schema_name, json).ok();
        assert_eq!(hex.as_deref(), vector["hex"].as_str(), "{line}");
    }
}
