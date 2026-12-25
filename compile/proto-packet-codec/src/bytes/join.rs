use crate::Codec;
use proto_packet::Error;
use proto_packet_gen::{FieldLayout, FieldPresence, StructLayout};
use proto_packet_tree::{Struct, TypeTag};
use std::num::NonZeroU16;

/// The largest tag number of a message that is a bit.
const BIT_TAGS: u16 = 64;

impl Codec<'_> {
    //! Join

    /// Joins the `elements` of a list or a set of the `base` type to its bytes.
    pub(crate) fn join_list(&self, base: &TypeTag, elements: &[Vec<u8>]) -> Result<Vec<u8>, Error> {
        if elements.is_empty() {
            return Ok(Vec::default());
        }
        if self.is_bit(base) {
            return Ok(self.join_bits(elements, true));
        }
        match self.size(base) {
            Some(size) if size != 0 => self.checked(elements.concat()),
            _ => {
                let mut bytes: Vec<u8> = self.end(elements.len())?.to_vec();
                bytes.extend(self.join_entries(elements)?);
                self.checked(bytes)
            }
        }
    }

    /// Joins the `elements` of an array of the `base` type to its bytes.
    pub(crate) fn join_array(
        &self,
        base: &TypeTag,
        elements: &[Vec<u8>],
    ) -> Result<Vec<u8>, Error> {
        if self.is_bit(base) {
            Ok(self.join_bits(elements, false))
        } else if self.size(base).is_some() {
            self.checked(elements.concat())
        } else {
            self.join_entries(elements)
        }
    }

    /// Joins the `keys` and the `values` of a map of the `key` type to the `value` type.
    pub(crate) fn join_map(
        &self,
        key: &TypeTag,
        value: &TypeTag,
        keys: &[Vec<u8>],
        values: &[Vec<u8>],
    ) -> Result<Vec<u8>, Error> {
        if keys.is_empty() {
            return Ok(Vec::default());
        }
        let keys: Vec<u8> = self.join_list(key, keys)?;
        let mut bytes: Vec<u8> = self.end(4 + keys.len())?.to_vec();
        bytes.extend(keys);
        bytes.extend(self.join_array(value, values)?);
        self.checked(bytes)
    }

    /// Joins the `value` of an option of the `base` type to its bytes, or none when it is absent.
    pub(crate) fn join_option(
        &self,
        base: &TypeTag,
        value: Option<Vec<u8>>,
    ) -> Result<Vec<u8>, Error> {
        let has_presence: bool = !self.layout().is_never_zero(base);
        match value {
            Some(value) if has_presence => self.checked([&[1], value.as_slice()].concat()),
            Some(value) => Ok(value),
            None => {
                let size: usize = self.size(base).unwrap_or(0);
                self.zeros(size.saturating_add(usize::from(has_presence)))
            }
        }
    }

    /// Joins the value of each of the `fields` of the `structure`, or none for an absent one.
    pub(crate) fn join_struct(
        &self,
        structure: &Struct,
        fields: Vec<Option<Vec<u8>>>,
    ) -> Result<Vec<u8>, Error> {
        let layout: StructLayout = StructLayout::new(self.layout(), structure);
        debug_assert_eq!(fields.len(), layout.fields().len());

        let mut bytes: Vec<u8> = self.zeros(layout.ends_offset())?;
        let mut tail: Vec<Vec<u8>> = Vec::default();
        for (index, value) in fields.into_iter().enumerate() {
            if let FieldPresence::Bit { offset, bit } = layout.presences()[index] {
                bytes[offset] |= u8::from(value.is_some()) << bit;
            }
            let value: Vec<u8> = value.unwrap_or_default();
            match layout.fields()[index] {
                FieldLayout::Bytes { offset, .. } => {
                    bytes[offset..offset + value.len()].copy_from_slice(value.as_slice());
                }
                FieldLayout::Bit { offset, bit } => {
                    bytes[offset] |= u8::from(value == [1]) << bit;
                }
                FieldLayout::Tail { .. } => tail.push(value),
            }
        }
        if !tail.is_empty() {
            bytes.extend(self.join_entries(tail.as_slice())?);
        }
        self.checked(bytes)
    }

    /// Joins the tag number and the value of each of the `fields` of a message.
    ///
    /// # Note
    /// - A message is the count of its high tags, a bit for each other tag, its high tags, the ends
    ///   of its values and its values.
    /// - The values are in the order of the tag numbers.
    pub(crate) fn join_message(
        &self,
        mut fields: Vec<(NonZeroU16, Vec<u8>)>,
    ) -> Result<Vec<u8>, Error> {
        if fields.is_empty() {
            return Ok(Vec::default());
        }
        fields.sort_by_key(|(tag_number, _): &(NonZeroU16, Vec<u8>)| *tag_number);
        let (tag_numbers, values): (Vec<NonZeroU16>, Vec<Vec<u8>>) = fields.into_iter().unzip();
        let mut bits: u64 = 0;
        let mut high_count: u16 = 0;
        let mut high_tags: Vec<u8> = Vec::default();
        for tag_number in tag_numbers {
            if tag_number.get() <= BIT_TAGS {
                bits |= 1 << (tag_number.get() - 1);
            } else {
                high_count += 1;
                high_tags.extend(tag_number.get().to_le_bytes());
            }
        }
        let mut bytes: Vec<u8> = high_count.to_le_bytes().to_vec();
        bytes.extend(bits.to_le_bytes());
        bytes.extend(high_tags);
        bytes.extend(self.join_entries(values.as_slice())?);
        self.checked(bytes)
    }

    /// Joins the `tag_number` and the `value` of the case of a variant.
    pub(crate) fn join_variant(
        &self,
        tag_number: NonZeroU16,
        value: &[u8],
    ) -> Result<Vec<u8>, Error> {
        self.checked([tag_number.get().to_le_bytes().as_slice(), value].concat())
    }
}

impl Codec<'_> {
    //! Join Entries

    /// Joins the end list of the `entries` and the entries.
    ///
    /// # Note
    /// - The end list has the end of each entry but the last, from its own start.
    fn join_entries(&self, entries: &[Vec<u8>]) -> Result<Vec<u8>, Error> {
        let mut end: usize = 4 * entries.len().saturating_sub(1);
        let mut bytes: Vec<u8> = Vec::with_capacity(end);
        for entry in entries.iter().rev().skip(1).rev() {
            end += entry.len();
            bytes.extend(self.end(end)?);
        }
        bytes.extend(entries.concat());
        self.checked(bytes)
    }

    /// Joins the `bits`, each the byte of a `bool`, and a 1 bit after them when it `is_ended`.
    fn join_bits(&self, bits: &[Vec<u8>], is_ended: bool) -> Vec<u8> {
        let mut bytes: Vec<u8> = vec![0; (bits.len() + usize::from(is_ended)).div_ceil(8)];
        for (index, bit) in bits.iter().enumerate() {
            bytes[index / 8] |= u8::from(*bit == [1]) << (index % 8);
        }
        if is_ended {
            bytes[bits.len() / 8] |= 1 << (bits.len() % 8);
        }
        bytes
    }

    /// Gets the bytes of the `end` or the count.
    fn end(&self, end: usize) -> Result<[u8; 4], Error> {
        u32::try_from(end)
            .map(u32::to_le_bytes)
            .map_err(|_| Error::TooLarge)
    }

    /// Gets the zeros of an absent value of the `size`.
    fn zeros(&self, size: usize) -> Result<Vec<u8>, Error> {
        if u32::try_from(size).is_ok() {
            Ok(vec![0; size])
        } else {
            Err(Error::TooLarge)
        }
    }

    /// Checks that the `bytes` of a value aren't more than a value can have. Returns the bytes.
    fn checked(&self, bytes: Vec<u8>) -> Result<Vec<u8>, Error> {
        if u32::try_from(bytes.len()).is_ok() {
            Ok(bytes)
        } else {
            Err(Error::TooLarge)
        }
    }
}
