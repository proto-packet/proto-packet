use crate::{Codec, CodecError, Fixed, Native, Parts, Place, with_native};
use proto_packet::Error;
use proto_packet::io::Element;
use proto_packet::serial::Serial;
use proto_packet_tree::TypeTag;

impl Codec<'_> {
    //! Write JSON

    /// Writes the JSON of the value of the `type_tag` with the `bytes` to the end of the `json`.
    ///
    /// # Note
    /// - The value is at the `place`, with the `levels` that are left for it.
    ///
    /// # Errors
    /// Returns an error if the `bytes` aren't a valid encoding of the type.
    pub(crate) fn write_json(
        &self,
        place: Place<'_>,
        type_tag: &TypeTag,
        bytes: &[u8],
        levels: usize,
        json: &mut String,
    ) -> Result<(), CodecError> {
        let invalid = |error: Error| CodecError::new(place, error);
        match type_tag {
            TypeTag::Named(name) => self.write_named(place, name, bytes, levels, json),
            TypeTag::Fixed(fixed) => {
                let fixed_value: Fixed = Fixed::from_bytes(*fixed, bytes).map_err(invalid)?;
                json.push_str(format!("\"{}\"", fixed_value.to_text(*fixed)).as_str());
                Ok(())
            }
            TypeTag::List { base } if self.is_byte(base) => {
                self.write_native::<Vec<u8>>(place, bytes, json)
            }
            TypeTag::List { base } => {
                let elements: Parts<'_> = self.split_list(base, bytes).map_err(invalid)?;
                self.write_elements(place, base, elements.as_slice(), levels, json)
            }
            TypeTag::Array { len, base } => {
                let len: usize = len.get() as usize;
                let elements: Parts<'_> = self.split_array(base, len, bytes).map_err(invalid)?;
                if self.is_byte(base) {
                    self.write_native::<Vec<u8>>(place, bytes, json)
                } else {
                    self.write_elements(place, base, elements.as_slice(), levels, json)
                }
            }
            TypeTag::Set { base } => {
                let elements: Parts<'_> = self.split_list(base, bytes).map_err(invalid)?;
                self.write_elements(place, base, elements.as_slice(), levels, json)?;
                match self.is_increasing(base, elements.as_slice()) {
                    Ok(true) => Ok(()),
                    Ok(false) => Err(invalid(Error::InvalidSet)),
                    Err(error) => Err(invalid(error)),
                }
            }
            TypeTag::Map { key, value } => self.write_map(place, key, value, bytes, levels, json),
            TypeTag::Option { base } => {
                let value: Option<&[u8]> = self.split_option(base, bytes).map_err(invalid)?;
                self.write_option(place, base, value, levels, json)
            }
            _ => with_native!(
                type_tag,
                T => self.write_native::<T>(place, bytes, json),
                _ => Ok(())
            ),
        }
    }

    /// Writes the JSON of the value of the native type `T` with the `bytes`.
    pub(crate) fn write_native<T>(
        &self,
        place: Place<'_>,
        bytes: &[u8],
        json: &mut String,
    ) -> Result<(), CodecError>
    where
        T: Element + Serial,
    {
        let value: Native<T> =
            Native::from_bytes(bytes).map_err(|error: Error| CodecError::new(place, error))?;
        let text: String = serde_json::to_string(&value)
            .map_err(|error: serde_json::Error| CodecError::new(place, error))?;
        json.push_str(text.as_str());
        Ok(())
    }
}
