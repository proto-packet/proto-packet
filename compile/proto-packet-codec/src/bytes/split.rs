use crate::Codec;
use proto_packet::Error;
use proto_packet_gen::{FieldLayout, FieldPresence, StructLayout};
use proto_packet_tree::{Struct, TypeTag};

/// The bytes of each value that a value holds.
pub(crate) type Parts<'b> = Vec<&'b [u8]>;

/// The size of an end or a count.
const END_SIZE: usize = 4;

impl Codec<'_> {
    //! Split

    /// Splits the `bytes` of a list or a set of the `base` type to its elements.
    pub(crate) fn split_list<'b>(
        &self,
        base: &TypeTag,
        bytes: &'b [u8],
    ) -> Result<Parts<'b>, Error> {
        if self.is_bit(base) {
            return self.split_bitset(bytes);
        }
        match self.size(base) {
            Some(size) if size != 0 => {
                if bytes.len().is_multiple_of(size) {
                    Ok(bytes.chunks_exact(size).collect())
                } else {
                    Err(Error::InvalidList)
                }
            }
            _ if bytes.is_empty() => Ok(Vec::default()),
            _ => match self.split_end(bytes)? {
                (0, _) => Err(Error::InvalidList),
                (count, entries) => self.split_entries(entries, count),
            },
        }
    }

    /// Splits the `bytes` of an array of the `len` of the `base` type to its elements.
    pub(crate) fn split_array<'b>(
        &self,
        base: &TypeTag,
        len: usize,
        bytes: &'b [u8],
    ) -> Result<Parts<'b>, Error> {
        if self.is_bit(base) {
            return self.split_bits(bytes, len);
        }
        match self.size(base) {
            Some(size) => {
                self.check_size(bytes, size.saturating_mul(len))?;
                Ok((0..len)
                    .map(|index: usize| &bytes[size * index..size * (index + 1)])
                    .collect())
            }
            None => self.split_entries(bytes, len),
        }
    }

    /// Splits the `bytes` of a map of the `key` type to the `value` type to its keys and values.
    ///
    /// # Note
    /// - A map is the end of its keys, its keys as a list, and its values as an array.
    pub(crate) fn split_map<'b>(
        &self,
        key: &TypeTag,
        value: &TypeTag,
        bytes: &'b [u8],
    ) -> Result<(Parts<'b>, Parts<'b>), Error> {
        if bytes.is_empty() {
            return Ok((Vec::default(), Vec::default()));
        }
        let (end, _): (usize, &[u8]) = self.split_end(bytes)?;
        if end <= END_SIZE || end > bytes.len() {
            return Err(Error::InvalidMap);
        }
        let keys: Parts<'b> = self.split_list(key, &bytes[END_SIZE..end])?;
        let values: Parts<'b> = self.split_array(value, keys.len(), &bytes[end..])?;
        Ok((keys, values))
    }

    /// Splits the `bytes` of an option of the `base` type to its value, if it is present.
    ///
    /// # Note
    /// - An absent enum is zeros, and an absent variant is no bytes.
    /// - Any other type has a presence byte, and zeros after it when a fixed-size value is absent.
    pub(crate) fn split_option<'b>(
        &self,
        base: &TypeTag,
        bytes: &'b [u8],
    ) -> Result<Option<&'b [u8]>, Error> {
        let size: Option<usize> = self.size(base);
        if self.layout().is_never_zero(base) {
            let is_present: bool = match size {
                Some(size) => {
                    self.check_size(bytes, size)?;
                    !self.is_zeros(bytes)
                }
                None => !bytes.is_empty(),
            };
            return Ok(is_present.then_some(bytes));
        }
        match bytes {
            [] => Err(Error::TooShort {
                expected: 1,
                actual: 0,
            }),
            [1, value @ ..] => Ok(Some(value)),
            [0, zeros @ ..] => {
                self.check_size(zeros, size.unwrap_or(0))?;
                if self.is_zeros(zeros) {
                    Ok(None)
                } else {
                    Err(Error::InvalidOptional)
                }
            }
            _ => Err(Error::InvalidOptional),
        }
    }

    /// Splits the `bytes` of the `structure` to the value of each field, if it is present.
    pub(crate) fn split_struct<'b>(
        &self,
        structure: &Struct,
        bytes: &'b [u8],
    ) -> Result<Vec<Option<&'b [u8]>>, Error> {
        let layout: StructLayout = StructLayout::new(self.layout(), structure);
        if layout.is_fixed_size() {
            self.check_size(bytes, layout.size())?;
        } else if bytes.len() < layout.size() {
            return Err(Error::TooShort {
                expected: layout.size(),
                actual: bytes.len(),
            });
        }
        if let Some((offset, used)) = layout.partial_bits_byte()
            && bytes[offset] >> used != 0
        {
            return Err(Error::InvalidBitPadding);
        }
        let tail: Parts<'b> = if layout.is_fixed_size() {
            Vec::default()
        } else {
            self.split_entries(&bytes[layout.ends_offset()..], layout.ends_count() + 1)?
        };
        layout
            .fields()
            .iter()
            .zip(layout.presences())
            .map(|(field, presence): (&FieldLayout, &FieldPresence)| {
                self.split_field(bytes, tail.as_slice(), *field, *presence)
            })
            .collect()
    }

    /// Gets the value of a field of a struct with the `bytes` and the `tail`, if it is present.
    fn split_field<'b>(
        &self,
        bytes: &'b [u8],
        tail: &[&'b [u8]],
        field: FieldLayout,
        presence: FieldPresence,
    ) -> Result<Option<&'b [u8]>, Error> {
        let value: &'b [u8] = match field {
            FieldLayout::Bytes { offset, size } => &bytes[offset..offset + size],
            FieldLayout::Bit { offset, bit } => self.bit(bytes[offset], bit),
            FieldLayout::Tail { index, .. } => tail[index],
        };
        let is_empty: bool = match field {
            FieldLayout::Tail { .. } => value.is_empty(),
            _ => self.is_zeros(value),
        };
        let is_present: bool = match presence {
            FieldPresence::Required => true,
            FieldPresence::Bit { offset, bit } => bytes[offset] >> bit & 1 == 1,
            FieldPresence::Zero | FieldPresence::Empty => !is_empty,
        };
        if is_present {
            Ok(Some(value))
        } else if is_empty {
            Ok(None)
        } else {
            Err(Error::InvalidOptional)
        }
    }
}

impl Codec<'_> {
    //! Split Entries

    /// Splits the `bytes` to the end or the count they start with, and the rest.
    fn split_end<'b>(&self, bytes: &'b [u8]) -> Result<(usize, &'b [u8]), Error> {
        match bytes.split_first_chunk::<END_SIZE>() {
            Some((end, rest)) => Ok((u32::from_le_bytes(*end) as usize, rest)),
            None => Err(Error::TooShort {
                expected: END_SIZE,
                actual: bytes.len(),
            }),
        }
    }

    /// Splits the `bytes` of an end list and its entries to the `count` of entries.
    ///
    /// # Note
    /// - The end list has the end of each entry but the last, from its own start.
    fn split_entries<'b>(&self, bytes: &'b [u8], count: usize) -> Result<Parts<'b>, Error> {
        debug_assert!(count != 0);

        let ends: usize = END_SIZE.saturating_mul(count - 1);
        if bytes.len() < ends {
            return Err(Error::TooShort {
                expected: ends,
                actual: bytes.len(),
            });
        }
        let mut entries: Parts<'b> = Vec::with_capacity(count);
        let mut start: usize = ends;
        for index in 0..count - 1 {
            let (end, _): (usize, &[u8]) = self.split_end(&bytes[END_SIZE * index..])?;
            entries.push(bytes.get(start..end).ok_or(Error::InvalidEnd)?);
            start = end;
        }
        entries.push(&bytes[start..]);
        Ok(entries)
    }
}

impl Codec<'_> {
    //! Split Bits

    /// Splits the `bytes` of a bitset to its bits, each as the byte of a `bool`.
    ///
    /// # Note
    /// - A 1 bit is after the last bit, and then 0 bits to the end of the byte.
    fn split_bitset(&self, bytes: &[u8]) -> Result<Parts<'static>, Error> {
        let Some(last) = bytes.last() else {
            return Ok(Vec::default());
        };
        if *last == 0 || (*last == 1 && bytes.len() == 1) {
            return Err(Error::InvalidBitPadding);
        }
        let len: usize = 8 * (bytes.len() - 1) + last.ilog2() as usize;
        Ok(self.bits(bytes, len))
    }

    /// Splits the `bytes` of the `len` of bits to the bits, each as the byte of a `bool`.
    ///
    /// # Note
    /// - The bits after the last one are 0 bits.
    fn split_bits(&self, bytes: &[u8], len: usize) -> Result<Parts<'static>, Error> {
        self.check_size(bytes, len.div_ceil(8))?;
        if !len.is_multiple_of(8) && bytes[len / 8] >> (len % 8) != 0 {
            return Err(Error::InvalidBitPadding);
        }
        Ok(self.bits(bytes, len))
    }

    /// Gets the first `len` bits of the `bytes`, each as the byte of a `bool`.
    fn bits(&self, bytes: &[u8], len: usize) -> Parts<'static> {
        (0..len)
            .map(|index: usize| self.bit(bytes[index / 8], (index % 8) as u8))
            .collect()
    }

    /// Gets the `bit` of the `byte` as the byte of a `bool`.
    fn bit(&self, byte: u8, bit: u8) -> &'static [u8] {
        if byte >> bit & 1 == 1 { &[1] } else { &[0] }
    }
}

impl Codec<'_> {
    //! Split Checks

    /// Checks that the `bytes` have the `size`.
    fn check_size(&self, bytes: &[u8], size: usize) -> Result<(), Error> {
        let expected: usize = size;
        let actual: usize = bytes.len();
        match actual {
            _ if actual < expected => Err(Error::TooShort { expected, actual }),
            _ if actual > expected => Err(Error::TooLong { expected, actual }),
            _ => Ok(()),
        }
    }

    /// Checks if the `bytes` are all zeros.
    fn is_zeros(&self, bytes: &[u8]) -> bool {
        bytes.iter().all(|byte: &u8| *byte == 0)
    }
}
