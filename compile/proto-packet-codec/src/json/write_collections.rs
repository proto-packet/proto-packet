use crate::{Codec, CodecError, Parts, Place, with_native};
use proto_packet::Error;
use proto_packet::serial::Serial;
use proto_packet_tree::TypeTag;

impl Codec<'_> {
    //! Write Collections

    /// Writes the array of the `elements` of the `base` type.
    pub(crate) fn write_elements(
        &self,
        place: Place<'_>,
        base: &TypeTag,
        elements: &[&[u8]],
        levels: usize,
        json: &mut String,
    ) -> Result<(), CodecError> {
        json.push('[');
        for (index, element) in elements.iter().enumerate() {
            if index != 0 {
                json.push(',');
            }
            self.write_json(place.element(index), base, element, levels, json)?;
        }
        json.push(']');
        Ok(())
    }

    /// Writes the map of the `key` type to the `value` type with the `bytes`.
    ///
    /// # Note
    /// - It is an object when its keys are text or integers, and an array of its entries otherwise.
    pub(crate) fn write_map(
        &self,
        place: Place<'_>,
        key: &TypeTag,
        value: &TypeTag,
        bytes: &[u8],
        levels: usize,
        json: &mut String,
    ) -> Result<(), CodecError> {
        let invalid = |error: Error| CodecError::new(place, error);
        let (keys, values): (Parts<'_>, Parts<'_>) =
            self.split_map(key, value, bytes).map_err(invalid)?;
        let is_object: bool = self.is_text_key(key);
        json.push(if is_object { '{' } else { '[' });
        for (index, (key_bytes, value_bytes)) in keys.iter().zip(&values).enumerate() {
            let place: Place<'_> = place.element(index);
            if index != 0 {
                json.push(',');
            }
            let mut key_json: String = String::default();
            self.write_json(place, key, key_bytes, levels, &mut key_json)?;
            match (is_object, key_json.starts_with('"')) {
                (true, true) => json.push_str(format!("{key_json}:").as_str()),
                (true, false) => json.push_str(format!("\"{key_json}\":").as_str()),
                (false, _) => json.push_str(format!("[{key_json},").as_str()),
            }
            self.write_json(place, value, value_bytes, levels, json)?;
            if !is_object {
                json.push(']');
            }
        }
        json.push(if is_object { '}' } else { ']' });
        if self.is_increasing(key, keys.as_slice()).map_err(invalid)? {
            Ok(())
        } else {
            Err(invalid(Error::InvalidMap))
        }
    }

    /// Checks if a value of the `type_tag` can be the key of an object, as text or an integer.
    pub(crate) fn is_text_key(&self, type_tag: &TypeTag) -> bool {
        with_native!(
            type_tag,
            T => T::IS_TEXT_KEY,
            _ => matches!(type_tag, TypeTag::Fixed(_)) || self.layout().is_enum(type_tag)
        )
    }

    /// Writes the optional `value` of the `base` type.
    ///
    /// # Note
    /// - A value of an optional type is an array of zero or one values.
    pub(crate) fn write_option(
        &self,
        place: Place<'_>,
        base: &TypeTag,
        value: Option<&[u8]>,
        levels: usize,
        json: &mut String,
    ) -> Result<(), CodecError> {
        if matches!(base, TypeTag::Option { .. }) {
            self.write_elements(place, base, value.as_slice(), levels, json)
        } else if let Some(value) = value {
            self.write_json(place, base, value, levels, json)
        } else {
            json.push_str("null");
            Ok(())
        }
    }
}
