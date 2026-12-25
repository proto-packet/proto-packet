use proto_packet_codec::CodecError;
use proto_packet_test_codec::{JsonVector, Vector, codec, from_hex, to_hex, type_tag};
use proto_packet_tree::TypeTag;

#[test]
fn decodes_every_vector() {
    for vector in Vector::read("encodings.jsonl") {
        let type_tag: TypeTag = type_tag(vector.type_name.as_str());
        let json: Result<String, CodecError> =
            codec().decode(&type_tag, from_hex(vector.hex.as_str()).as_slice());
        assert_eq!(json.as_deref(), Ok(vector.json.as_str()), "{vector:?}");
    }
}

#[test]
fn encodes_every_vector() {
    for vector in Vector::read("encodings.jsonl") {
        let type_tag: TypeTag = type_tag(vector.type_name.as_str());
        let hex: Result<String, CodecError> = codec()
            .encode(&type_tag, vector.json.as_str())
            .map(|bytes: Vec<u8>| to_hex(bytes.as_slice()));
        assert_eq!(hex.as_deref(), Ok(vector.hex.as_str()), "{vector:?}");
    }
}

#[test]
fn rejects_every_invalid_vector() {
    for vector in Vector::read("invalid.jsonl") {
        let type_tag: TypeTag = type_tag(vector.type_name.as_str());
        let result: Result<String, CodecError> =
            codec().decode(&type_tag, from_hex(vector.hex.as_str()).as_slice());
        assert!(result.is_err(), "{vector:?}");
    }
}

#[test]
fn reads_every_json_vector() {
    for vector in JsonVector::read() {
        let type_tag: TypeTag = type_tag(vector.type_name.as_str());
        let Some(json) = &vector.json else {
            let bytes: Vec<u8> = from_hex(vector.hex.as_ref().unwrap());
            assert!(codec().decode(&type_tag, &bytes).is_err(), "{vector:?}");
            continue;
        };
        let hex: Option<String> = codec()
            .encode(&type_tag, json)
            .ok()
            .map(|bytes: Vec<u8>| to_hex(bytes.as_slice()));
        assert_eq!(hex, vector.hex, "{vector:?}");
    }
}
