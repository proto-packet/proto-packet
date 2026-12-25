use crate::json::ValueSeed;
use proto_packet::Error;
use proto_packet::support::parse_tag;
use proto_packet_tree::{TypeTag, Variant, VariantCase};
use serde::de::{Error as _, IgnoredAny, MapAccess};
use std::num::NonZeroU16;

impl ValueSeed<'_> {
    //! Read Variants

    /// Reads the case of the `variant` with the `name`, which has no value.
    pub(crate) fn read_empty_case<E>(self, variant: &Variant, name: &str) -> Result<Vec<u8>, E>
    where
        E: serde::de::Error,
    {
        match variant.case_with_name(name) {
            Some(case) if case.type_tag().is_none() => self
                .codec
                .join_variant(case.tag_number(), &[])
                .map_err(E::custom),
            _ => Err(self.unknown_case(name)),
        }
    }

    /// Reads the case of the `variant` from the `map`, which has only one key.
    ///
    /// # Note
    /// - The key of a case is its name, or its tag number when the value is its bytes.
    /// - A case without a value has `null`, or no bytes.
    pub(crate) fn read_variant<'de, A>(
        self,
        variant: &Variant,
        mut map: A,
    ) -> Result<Vec<u8>, A::Error>
    where
        A: MapAccess<'de>,
    {
        let key: String = map
            .next_key::<String>()?
            .ok_or_else(|| A::Error::custom("a variant without a case"))?;
        let named: Option<&VariantCase> = variant.case_with_name(key.as_str());
        let (tag_number, value): (NonZeroU16, Vec<u8>) = if let Some(case) = named {
            let value: Vec<u8> = match case.type_tag() {
                Some(type_tag) => {
                    map.next_value_seed(self.held(self.place.member(key.as_str()), type_tag))?
                }
                None => map.next_value::<()>().map(|()| Vec::default())?,
            };
            (case.tag_number(), value)
        } else {
            let tag_number: NonZeroU16 =
                parse_tag(key.as_str()).ok_or_else(|| self.unknown_case(key.as_str()))?;
            let case: Option<&VariantCase> = variant.case_with_tag_number(tag_number);
            let type_tag: Option<&TypeTag> = case.and_then(VariantCase::type_tag);
            let value: Vec<u8> = self.read_encoded(key.as_str(), type_tag, &mut map)?;
            if case.is_some() && type_tag.is_none() && !value.is_empty() {
                return Err(A::Error::custom(Error::TooLong {
                    expected: 0,
                    actual: value.len(),
                }));
            }
            (tag_number, value)
        };
        if map.next_key::<IgnoredAny>()?.is_some() {
            return Err(A::Error::custom("a variant with more than one case"));
        }
        self.codec
            .join_variant(tag_number, value.as_slice())
            .map_err(A::Error::custom)
    }

    /// Gets the error of a case with the unknown `name`.
    pub(crate) fn unknown_case<E>(self, name: &str) -> E
    where
        E: serde::de::Error,
    {
        E::custom(format!("an unknown case `{name}`"))
    }
}
