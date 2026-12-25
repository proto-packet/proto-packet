use crate::json::ValueSeed;
use crate::{CodecError, Native, Place};
use proto_packet::support::parse_tag;
use proto_packet_tree::{Message, MessageField, TypeTag, WithTypeTag};
use serde::de::{Error, IgnoredAny, MapAccess};
use std::num::NonZeroU16;

impl ValueSeed<'_> {
    //! Read Messages

    /// Reads the fields of the `message` from the `map`.
    ///
    /// # Note
    /// - The key of a field is its name, or its tag number when the value is its bytes.
    /// - A tag number the message doesn't have is an unknown field, and any other key is skipped.
    pub(crate) fn read_message<'de, A>(
        self,
        message: &Message,
        mut map: A,
    ) -> Result<Vec<u8>, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut fields: Vec<(NonZeroU16, Vec<u8>)> = Vec::default();
        let mut seen: Vec<NonZeroU16> = Vec::default();
        while let Some(key) = map.next_key::<String>()? {
            let named: Option<&MessageField> = message.field_with_name(key.as_str());
            let (tag_number, value): (NonZeroU16, Option<Vec<u8>>) =
                match (named, parse_tag(key.as_str())) {
                    (Some(field), _) => (
                        field.tag_number(),
                        self.read_member(key.as_str(), field.type_tag(), true, &mut map)?,
                    ),
                    (None, Some(tag_number)) => {
                        let type_tag: Option<&TypeTag> = message
                            .field_with_tag_number(tag_number)
                            .map(|field: &MessageField| field.type_tag());
                        let value: Vec<u8> = self.read_encoded(key.as_str(), type_tag, &mut map)?;
                        (tag_number, Some(value))
                    }
                    (None, None) => {
                        map.next_value::<IgnoredAny>()?;
                        continue;
                    }
                };
            if seen.contains(&tag_number) {
                return Err(self.repeated_field(key.as_str()));
            }
            seen.push(tag_number);
            fields.extend(value.map(|value: Vec<u8>| (tag_number, value)));
        }
        self.codec.join_message(fields).map_err(A::Error::custom)
    }

    /// Reads the next value of the `map`, which is the base-64 of the bytes of the member with the
    /// `name`.
    ///
    /// # Note
    /// - The bytes are checked when the `type_tag` is known.
    pub(crate) fn read_encoded<'de, A>(
        self,
        name: &str,
        type_tag: Option<&TypeTag>,
        map: &mut A,
    ) -> Result<Vec<u8>, A::Error>
    where
        A: MapAccess<'de>,
    {
        let bytes: Vec<u8> = map.next_value::<Native<Vec<u8>>>()?.into_value();
        if let Some(type_tag) = type_tag {
            let place: Place<'_> = self.place.member(name);
            self.codec
                .write_json(
                    place,
                    type_tag,
                    bytes.as_slice(),
                    self.levels,
                    &mut String::default(),
                )
                .map_err(|error: CodecError| {
                    self.failed
                        .borrow_mut()
                        .get_or_insert_with(|| error.place().to_string());
                    A::Error::custom(error.message())
                })?;
        }
        Ok(bytes)
    }
}
