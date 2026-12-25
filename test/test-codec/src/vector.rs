use crate::read_vectors;
use serde::Deserialize;

/// A test vector, which is a line of a file in `test/vectors`.
#[derive(Clone, Debug, Deserialize)]
pub struct Vector {
    /// The schema name of the type.
    #[serde(rename = "type")]
    pub type_name: String,

    /// The hex of the bytes.
    pub hex: String,

    /// The JSON of a valid encoding.
    #[serde(default)]
    pub json: String,

    /// The Rust error of an invalid encoding.
    #[serde(default)]
    pub error: String,
}

impl Vector {
    //! Read

    /// Reads the vectors in the `file` of `test/vectors`.
    pub fn read(file: &str) -> Vec<Self> {
        read_vectors(file)
    }
}
