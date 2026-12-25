use crate::{Codec, Fixed, Native, Parts, with_native};
use proto_packet::Error;
use proto_packet_tree::{QualifiedName, TypeDec, TypeTag};
use std::cmp::Ordering;

impl Codec<'_> {
    //! Order

    /// Checks if the `values` of the `type_tag` are strictly increasing.
    ///
    /// # Note
    /// - Each value must be a valid encoding.
    pub(crate) fn is_increasing(
        &self,
        type_tag: &TypeTag,
        values: &[&[u8]],
    ) -> Result<bool, Error> {
        for pair in values.windows(2) {
            if self.compare(type_tag, pair[0], pair[1])? != Ordering::Less {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Gets the indexes of the `values` of the `type_tag` in their order.
    ///
    /// Returns `None` if two of the values are the same.
    ///
    /// # Note
    /// - Each value must be a valid encoding.
    pub(crate) fn sorted_indexes(
        &self,
        type_tag: &TypeTag,
        values: &[Vec<u8>],
    ) -> Result<Option<Vec<usize>>, Error> {
        let mut result: Result<(), Error> = Ok(());
        let mut indexes: Vec<usize> = (0..values.len()).collect();
        indexes.sort_by(|a: &usize, b: &usize| {
            self.compare(type_tag, values[*a].as_slice(), values[*b].as_slice())
                .unwrap_or_else(|error: Error| {
                    result = Err(error);
                    Ordering::Equal
                })
        });
        result?;
        let sorted: Vec<&[u8]> = indexes
            .iter()
            .map(|index: &usize| values[*index].as_slice())
            .collect();
        Ok(self
            .is_increasing(type_tag, sorted.as_slice())?
            .then_some(indexes))
    }
}

impl Codec<'_> {
    //! Compare

    /// Compares the values of the `type_tag` with the bytes `a` and `b`.
    ///
    /// # Note
    /// - The elements of a collection are compared in order, and then their count.
    /// - An absent value is before every other one.
    fn compare(&self, type_tag: &TypeTag, a: &[u8], b: &[u8]) -> Result<Ordering, Error> {
        match type_tag {
            TypeTag::Named(name) => self.compare_named(name, a, b),
            TypeTag::Fixed(fixed) => {
                Ok(Fixed::from_bytes(*fixed, a)?.cmp(&Fixed::from_bytes(*fixed, b)?))
            }
            TypeTag::List { base } | TypeTag::Set { base } => {
                self.compare_parts(base, &self.split_list(base, a)?, &self.split_list(base, b)?)
            }
            TypeTag::Array { len, base } => {
                let len: usize = len.get() as usize;
                self.compare_parts(
                    base,
                    &self.split_array(base, len, a)?,
                    &self.split_array(base, len, b)?,
                )
            }
            TypeTag::Map { key, value } => self.compare_maps(key, value, a, b),
            TypeTag::Option { base } => self.compare_options(
                base,
                self.split_option(base, a)?,
                self.split_option(base, b)?,
            ),
            _ => with_native!(
                type_tag,
                T => Ok(Native::<T>::from_bytes(a)?
                    .into_value()
                    .cmp(&Native::<T>::from_bytes(b)?.into_value())),
                _ => Ok(Ordering::Equal)
            ),
        }
    }

    /// Compares the values of the type with the `name` with the bytes `a` and `b`.
    ///
    /// # Note
    /// - A struct is compared by its fields.
    /// - A message or a variant is compared by its bytes.
    fn compare_named(&self, name: &QualifiedName, a: &[u8], b: &[u8]) -> Result<Ordering, Error> {
        match self.type_dec(name) {
            Ok(TypeDec::Struct(structure)) => {
                let a: Vec<Option<&[u8]>> = self.split_struct(structure, a)?;
                let b: Vec<Option<&[u8]>> = self.split_struct(structure, b)?;
                for (index, field) in structure.fields().iter().enumerate() {
                    let order: Ordering =
                        self.compare_options(field.base_type_tag(), a[index], b[index])?;
                    if order != Ordering::Equal {
                        return Ok(order);
                    }
                }
                Ok(Ordering::Equal)
            }
            Ok(TypeDec::Enum(_)) => Ok(Native::<u16>::from_bytes(a)?
                .into_value()
                .cmp(&Native::<u16>::from_bytes(b)?.into_value())),
            _ => Ok(a.cmp(b)),
        }
    }

    /// Compares the optional values `a` and `b` of the `base` type.
    fn compare_options(
        &self,
        base: &TypeTag,
        a: Option<&[u8]>,
        b: Option<&[u8]>,
    ) -> Result<Ordering, Error> {
        match (a, b) {
            (Some(a), Some(b)) => self.compare(base, a, b),
            (a, b) => Ok(a.is_some().cmp(&b.is_some())),
        }
    }

    /// Compares the elements `a` and `b` of the `base` type.
    fn compare_parts(&self, base: &TypeTag, a: &[&[u8]], b: &[&[u8]]) -> Result<Ordering, Error> {
        for (a, b) in a.iter().zip(b) {
            let order: Ordering = self.compare(base, a, b)?;
            if order != Ordering::Equal {
                return Ok(order);
            }
        }
        Ok(a.len().cmp(&b.len()))
    }

    /// Compares the maps of the `key` type to the `value` type with the bytes `a` and `b`.
    ///
    /// # Note
    /// - The entries are compared in order, each by its key and then its value.
    fn compare_maps(
        &self,
        key: &TypeTag,
        value: &TypeTag,
        a: &[u8],
        b: &[u8],
    ) -> Result<Ordering, Error> {
        let (a_keys, a_values): (Parts<'_>, Parts<'_>) = self.split_map(key, value, a)?;
        let (b_keys, b_values): (Parts<'_>, Parts<'_>) = self.split_map(key, value, b)?;
        for index in 0..a_keys.len().min(b_keys.len()) {
            let order: Ordering = self
                .compare(key, a_keys[index], b_keys[index])?
                .then(self.compare(value, a_values[index], b_values[index])?);
            if order != Ordering::Equal {
                return Ok(order);
            }
        }
        Ok(a_keys.len().cmp(&b_keys.len()))
    }
}
