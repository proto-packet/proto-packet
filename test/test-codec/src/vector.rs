use serde::Deserialize;
use std::path::PathBuf;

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
        let path: PathBuf = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../vectors")
            .join(file);
        let vectors: Vec<Self> = std::fs::read_to_string(path)
            .expect("the vectors")
            .lines()
            .map(|line: &str| serde_json::from_str(line).expect("a vector"))
            .collect();
        assert!(!vectors.is_empty());
        vectors
    }
}
