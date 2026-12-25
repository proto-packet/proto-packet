use crate::read_vectors;
use serde::Deserialize;

/// A JSON test vector, which is a line of `test/vectors/json.jsonl`.
#[derive(Clone, Debug, Deserialize)]
pub struct JsonVector {
    /// The schema name of the type.
    #[serde(rename = "type")]
    pub type_name: String,

    /// The JSON text.
    pub json: String,

    /// The hex of the bytes that the text reads to. A text that isn't read has none.
    pub hex: Option<String>,
}

impl JsonVector {
    //! Read

    /// Reads the JSON vectors.
    pub fn read() -> Vec<Self> {
        read_vectors("json.jsonl")
    }
}
