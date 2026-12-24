use crate::{Codec, CodecError, Native, Place};
use proto_packet::Error;
use proto_packet::message::MessageRef;
use proto_packet::variant::VariantRef;
use proto_packet_tree::{
    Enum, Message, QualifiedName, Struct, TypeDec, Variant, WithCaseName, WithFieldName,
    WithTypeTag,
};
use std::num::NonZeroU16;

impl Codec<'_> {
    //! Write Named Types

    /// Writes the value of the type with the `name` and the `bytes`.
    ///
    /// # Note
    /// - A struct, a message or a variant is a level, and a value in it has one level less.
    pub(crate) fn write_named(
        &self,
        place: Place<'_>,
        name: &QualifiedName,
        bytes: &[u8],
        levels: usize,
        json: &mut String,
    ) -> Result<(), CodecError> {
        let type_dec: &TypeDec = self
            .type_dec(name)
            .map_err(|message: String| CodecError::new(place, message))?;
        if let TypeDec::Enum(enumeration) = type_dec {
            return self.write_enum(place, enumeration, bytes, json);
        }
        let levels: usize = levels
            .checked_sub(1)
            .ok_or_else(|| CodecError::new(place, Error::NestedTooDeep))?;
        match type_dec {
            TypeDec::Struct(structure) => self.write_struct(place, structure, bytes, levels, json),
            TypeDec::Message(message) => self.write_message(place, message, bytes, levels, json),
            TypeDec::Variant(variant) => self.write_variant(place, variant, bytes, levels, json),
            TypeDec::Enum(_) | TypeDec::Service(_) => Ok(()),
        }
    }

    /// Writes the `structure` with the `bytes`, without its absent fields.
    fn write_struct(
        &self,
        place: Place<'_>,
        structure: &Struct,
        bytes: &[u8],
        levels: usize,
        json: &mut String,
    ) -> Result<(), CodecError> {
        let values: Vec<Option<&[u8]>> = self
            .split_struct(structure, bytes)
            .map_err(|error: Error| CodecError::new(place, error))?;
        json.push('{');
        for (field, value) in structure.fields().iter().zip(values) {
            if let Some(value) = value {
                let name: &str = field.field_name().value();
                self.write_name(name, json);
                self.write_json(
                    place.member(name),
                    field.base_type_tag(),
                    value,
                    levels,
                    json,
                )?;
            }
        }
        json.push('}');
        Ok(())
    }

    /// Writes the `message` with the `bytes`, with the fields it doesn't know after its fields.
    ///
    /// # Note
    /// - The fields are in the order they are declared.
    /// - An unknown field is its tag number and its bytes.
    fn write_message(
        &self,
        place: Place<'_>,
        message: &Message,
        bytes: &[u8],
        levels: usize,
        json: &mut String,
    ) -> Result<(), CodecError> {
        let encoded: MessageRef<'_> =
            MessageRef::new(bytes).map_err(|error: Error| CodecError::new(place, error))?;
        json.push('{');
        for field in message.fields() {
            if let Some(encoded_field) = encoded.field(field.tag_number().get()) {
                let name: &str = field.field_name().value();
                let value: &[u8] = encoded_field.value();
                self.write_name(name, json);
                self.write_json(place.member(name), field.type_tag(), value, levels, json)?;
            }
        }
        for field in encoded.iter() {
            let is_known: bool = NonZeroU16::new(field.tag())
                .is_some_and(|tag: NonZeroU16| message.field_with_tag_number(tag).is_some());
            if !is_known {
                self.write_name(field.tag().to_string().as_str(), json);
                self.write_native::<Vec<u8>>(place, field.value(), json)?;
            }
        }
        json.push('}');
        Ok(())
    }

    /// Writes the case of the `enumeration` with the `bytes`.
    ///
    /// # Note
    /// - An unrecognized case is its tag number.
    fn write_enum(
        &self,
        place: Place<'_>,
        enumeration: &Enum,
        bytes: &[u8],
        json: &mut String,
    ) -> Result<(), CodecError> {
        let tag_number: u16 = Native::<u16>::from_bytes(bytes)
            .map_err(|error: Error| CodecError::new(place, error))?
            .into_value();
        let tag_number: NonZeroU16 = NonZeroU16::new(tag_number)
            .ok_or_else(|| CodecError::new(place, Error::InvalidEnum))?;
        match enumeration.case_with_tag_number(tag_number) {
            Some(case) => json.push_str(format!("\"{}\"", case.case_name()).as_str()),
            None => json.push_str(tag_number.to_string().as_str()),
        }
        Ok(())
    }

    /// Writes the case of the `variant` with the `bytes`.
    ///
    /// # Note
    /// - A case is an object of its name to its value, and a case without a value is its name.
    /// - An unrecognized case is an object of its tag number to its bytes.
    fn write_variant(
        &self,
        place: Place<'_>,
        variant: &Variant,
        bytes: &[u8],
        levels: usize,
        json: &mut String,
    ) -> Result<(), CodecError> {
        let invalid = |error: Error| CodecError::new(place, error);
        let encoded: VariantRef<'_> = VariantRef::new(bytes).map_err(invalid)?;
        let Some(case) = variant.case_with_tag_number(encoded.tag()) else {
            json.push('{');
            self.write_name(encoded.tag().to_string().as_str(), json);
            self.write_native::<Vec<u8>>(place, encoded.value(), json)?;
            json.push('}');
            return Ok(());
        };
        let name: &str = case.case_name().value();
        let Some(type_tag) = case.type_tag() else {
            encoded.validate_empty_value().map_err(invalid)?;
            json.push_str(format!("\"{name}\"").as_str());
            return Ok(());
        };
        json.push('{');
        self.write_name(name, json);
        self.write_json(place.member(name), type_tag, encoded.value(), levels, json)?;
        json.push('}');
        Ok(())
    }

    /// Writes the `name` of a member of an object, with a comma before it unless it is the first.
    fn write_name(&self, name: &str, json: &mut String) {
        if !json.ends_with('{') {
            json.push(',');
        }
        json.push_str(format!("\"{name}\":").as_str());
    }
}
