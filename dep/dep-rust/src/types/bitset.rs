use crate::io::BitsetRef;
use alloc::vec::Vec;
use core::cmp::Ordering;
use core::fmt::{Debug, Formatter};

/// A list of bits, stored 8 to a byte from the least significant bit of each byte.
///
/// # Note
/// - The bits are kept as their encoding, with a 1 bit after them, so it is borrowed as is.
/// - A bitset is ordered like a list of `bool` values.
/// - So a bitset is ordered by its first bit that differs, and then by its length.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Default)]
pub struct Bitset {
    bytes: Vec<u8>,
    len: usize,
}

impl Bitset {
    //! Construction

    /// Creates a new empty [Bitset].
    pub const fn new() -> Self {
        Self {
            bytes: Vec::new(),
            len: 0,
        }
    }

    /// Creates the [Bitset] of the `len` bits, whose encoding is the `bytes`.
    pub(crate) fn from_parts(bytes: Vec<u8>, len: usize) -> Self {
        debug_assert_eq!(bytes.len(), BitsetRef::encoded_len_of(len));
        debug_assert!(bytes.last().is_none_or(|byte: &u8| byte >> (len % 8) == 1));

        Self { bytes, len }
    }
}

impl From<&[bool]> for Bitset {
    fn from(bits: &[bool]) -> Self {
        bits.iter().copied().collect()
    }
}

impl FromIterator<bool> for Bitset {
    fn from_iter<I>(bits: I) -> Self
    where
        I: IntoIterator<Item = bool>,
    {
        let mut bitset: Self = Self::new();
        for bit in bits {
            bitset.add_bit(bit);
        }
        bitset
    }
}

impl Ord for Bitset {
    fn cmp(&self, other: &Self) -> Ordering {
        self.as_encoded().cmp(&other.as_encoded())
    }
}

impl PartialOrd for Bitset {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Bitset {
    //! Bits

    /// Gets the number of bits.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Checks if there are no bits.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Gets the bit at the `index`, or `None` if the `index` is past the last bit.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<bool> {
        self.as_encoded().get(index)
    }

    /// Sets the bit at the `index` to the `bit`. Returns the previous bit.
    ///
    /// # Note
    /// - An `index` past the last bit leaves the bitset as it is, and returns `None`.
    pub fn set(&mut self, index: usize, bit: bool) -> Option<bool> {
        let previous: bool = self.get(index)?;
        let mask: u8 = 1 << (index % 8);
        if bit {
            self.bytes[index / 8] |= mask;
        } else {
            self.bytes[index / 8] &= !mask;
        }
        Some(previous)
    }

    /// Adds the `bit` to the end.
    ///
    /// # Note
    /// - The 1 bit after the bits moves up one place, and the `bit` takes its place.
    ///
    /// # Panics
    /// Panics if the bitset already holds the maximum number of bits.
    pub fn add_bit(&mut self, bit: bool) {
        assert!(self.len < BitsetRef::MAX_BITS, "bitset length overflow");
        let index: usize = self.len;
        if index == 0 {
            self.bytes.push(0);
        }
        let after: usize = index + 1;
        if after.is_multiple_of(8) {
            self.bytes.push(1);
        } else {
            self.bytes[after / 8] |= 1 << (after % 8);
        }
        self.len = after;
        self.set(index, bit);
    }

    /// Gets the iterator of the bits.
    pub fn iter(&self) -> impl Iterator<Item = bool> + '_ {
        self.as_encoded().iter()
    }

    /// Gets the encoded bytes, which are the bits, 8 to a byte, and then a 1 bit.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        self.bytes.as_slice()
    }

    /// Gets the bitset as an encoded bitset, which borrows its encoding.
    pub fn as_encoded(&self) -> BitsetRef<'_> {
        BitsetRef::from_parts(self.bytes.as_slice(), self.len)
    }
}

impl Debug for Bitset {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}
