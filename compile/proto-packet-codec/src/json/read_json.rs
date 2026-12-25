use crate::json::ValueSeed;
use crate::{Codec, CodecError, Place};
use proto_packet_tree::TypeTag;
use serde::de::DeserializeSeed;
use std::cell::RefCell;

impl Codec<'_> {
    //! Read JSON

    /// Reads the bytes of the value of the `type_tag` from the `json`.
    ///
    /// # Note
    /// - The value has the `levels` that are left for it.
    ///
    /// # Errors
    /// Returns an error if the `json` isn't a value of the type.
    pub(crate) fn read_json(
        &self,
        type_tag: &TypeTag,
        json: &str,
        levels: usize,
    ) -> Result<Vec<u8>, CodecError> {
        let failed: RefCell<Option<String>> = RefCell::default();
        let seed: ValueSeed<'_> = ValueSeed {
            codec: self,
            failed: &failed,
            place: Place::Whole,
            type_tag,
            levels,
        };
        let mut deserializer = serde_json::Deserializer::from_str(json);
        seed.deserialize(&mut deserializer)
            .and_then(|bytes: Vec<u8>| deserializer.end().map(|()| bytes))
            .map_err(|error: serde_json::Error| {
                CodecError::at(failed.take().unwrap_or_default(), error.to_string())
            })
    }
}
