use crate::python::{PyCode, PythonGenerator};

impl PythonGenerator {
    //! Codec Methods

    /// Adds the header of the `decode` method of the codec of the type with the `class`.
    pub(crate) fn decode_header(&self, code: &mut PyCode, class: &str) {
        let params: Vec<String> = ["self", "b: bytes", "s: int", "e: int", "levels: int"]
            .iter()
            .map(|param: &&str| param.to_string())
            .collect();
        code.header("def decode", &params, format!(" -> {class}:").as_str());
    }

    /// Adds the header of the encode method with the `name` of the codec of the type with the
    /// `class`. (ex: `encode` or `encode_fields`)
    pub(crate) fn encode_header(&self, code: &mut PyCode, name: &str, class: &str) {
        let params: Vec<String> = vec![
            "self".to_string(),
            format!("v: {class}"),
            "out: bytearray".to_string(),
            "levels: int".to_string(),
        ];
        code.header(format!("def {name}").as_str(), &params, " -> None:");
    }
}
