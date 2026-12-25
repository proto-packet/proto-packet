use serde::de::DeserializeOwned;
use std::path::PathBuf;

/// Reads the vectors in the `file` of `test/vectors`, which has one in each line.
pub(crate) fn read_vectors<T: DeserializeOwned>(file: &str) -> Vec<T> {
    let path: PathBuf = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../vectors")
        .join(file);
    let vectors: Vec<T> = std::fs::read_to_string(path)
        .expect("the vectors")
        .lines()
        .map(|line: &str| serde_json::from_str(line).expect("a vector"))
        .collect();
    assert!(!vectors.is_empty());
    vectors
}
