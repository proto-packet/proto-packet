use crate::Place;
use crate::json::{OptionSeed, ValueSeed};
use proto_packet_tree::{Struct, StructField, TypeTag, WithFieldName};
use serde::de::{Error, IgnoredAny, MapAccess, SeqAccess};

impl ValueSeed<'_> {
    //! Read Structs

    /// Reads the fields of the `structure` from the `map`.
    ///
    /// # Note
    /// - A field the struct doesn't have is skipped.
    pub(crate) fn read_struct<'de, A>(
        self,
        structure: &Struct,
        mut map: A,
    ) -> Result<Vec<u8>, A::Error>
    where
        A: MapAccess<'de>,
    {
        let fields: &[StructField] = structure.fields();
        let mut values: Vec<Option<Vec<u8>>> = vec![None; fields.len()];
        let mut seen: Vec<bool> = vec![false; fields.len()];
        while let Some(key) = map.next_key::<String>()? {
            let Some(index) = fields
                .iter()
                .position(|field: &StructField| field.field_name().value() == key.as_str())
            else {
                map.next_value::<IgnoredAny>()?;
                continue;
            };
            let field: &StructField = &fields[index];
            values[index] = self.read_member(
                key.as_str(),
                field.base_type_tag(),
                field.is_optional(),
                &mut map,
            )?;
            if std::mem::replace(&mut seen[index], true) {
                return Err(self.repeated_field(key.as_str()));
            }
        }
        for (field, value) in fields.iter().zip(&values) {
            if value.is_none() && !field.is_optional() {
                return Err(A::Error::custom(format!(
                    "missing field `{}`",
                    field.field_name()
                )));
            }
        }
        self.codec
            .join_struct(structure, values)
            .map_err(A::Error::custom)
    }

    /// Reads the fields of the `structure` from the `seq`, in the order they are declared.
    pub(crate) fn read_field_list<'de, A>(
        self,
        structure: &Struct,
        mut seq: A,
    ) -> Result<Vec<u8>, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let fields: &[StructField] = structure.fields();
        let mut values: Vec<Option<Vec<u8>>> = Vec::with_capacity(fields.len());
        for field in fields {
            let place: Place<'_> = self.place.member(field.field_name().value());
            let seed: ValueSeed<'_> = self.held(place, field.base_type_tag());
            let value: Option<Option<Vec<u8>>> = if field.is_optional() {
                seq.next_element_seed(OptionSeed { base: seed })?
            } else {
                seq.next_element_seed(seed)?.map(Some)
            };
            values.push(value.ok_or_else(|| A::Error::invalid_length(values.len(), &self))?);
        }
        if seq.next_element::<IgnoredAny>()?.is_some() {
            return Err(A::Error::invalid_length(fields.len() + 1, &self));
        }
        self.codec
            .join_struct(structure, values)
            .map_err(A::Error::custom)
    }

    /// Reads the next value of the `map`, which is the field with the `name` of the `type_tag`.
    ///
    /// Returns `None` when the field is absent.
    ///
    /// # Note
    /// - Only a field that `is_nullable` can be absent as `null`.
    /// - When the type is optional, `null` is a value of it.
    pub(crate) fn read_member<'de, A>(
        self,
        name: &str,
        type_tag: &TypeTag,
        is_nullable: bool,
        map: &mut A,
    ) -> Result<Option<Vec<u8>>, A::Error>
    where
        A: MapAccess<'de>,
    {
        let seed: ValueSeed<'_> = self.held(self.place.member(name), type_tag);
        if is_nullable && !matches!(type_tag, TypeTag::Option { .. }) {
            map.next_value_seed(OptionSeed { base: seed })
        } else {
            map.next_value_seed(seed).map(Some)
        }
    }

    /// Gets the error of the repeated field with the `name`.
    pub(crate) fn repeated_field<E>(self, name: &str) -> E
    where
        E: serde::de::Error,
    {
        E::custom(format!("duplicate field `{name}`"))
    }
}
