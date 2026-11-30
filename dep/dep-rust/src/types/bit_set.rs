use crate::io::EncodedBitSet;
use std::cmp::Ordering;
use std::fmt::{Debug, Formatter};

/// A list of bits, stored 8 to a byte from the least significant bit of each byte.
///
/// # Note
/// - A bitset is ordered like a list of `bool` values.
/// - So a bitset is ordered by its first bit that differs, & then by its length.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Default)]
pub struct BitSet {
    bits: Vec<u8>,
    len: usize,
}

impl BitSet {
    //! Construction

    /// Creates a new empty [BitSet].
    pub const fn new() -> Self {
        Self {
            bits: Vec::new(),
            len: 0,
        }
    }

    /// Creates the [BitSet] of the `len` bits in the `bits`, whose unused bits are 0.
    pub(crate) fn from_parts(bits: Vec<u8>, len: usize) -> Self {
        debug_assert_eq!(bits.len(), len.div_ceil(8));

        Self { bits, len }
    }
}

impl From<&[bool]> for BitSet {
    fn from(bits: &[bool]) -> Self {
        bits.iter().copied().collect()
    }
}

impl FromIterator<bool> for BitSet {
    fn from_iter<I>(bits: I) -> Self
    where
        I: IntoIterator<Item = bool>,
    {
        let mut bit_set: Self = Self::new();
        for bit in bits {
            bit_set.push(bit);
        }
        bit_set
    }
}

impl Ord for BitSet {
    fn cmp(&self, other: &Self) -> Ordering {
        self.as_encoded().cmp(&other.as_encoded())
    }
}

impl PartialOrd for BitSet {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl BitSet {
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
    /// - An `index` past the last bit leaves the bitset as it is, & returns `None`.
    pub fn set(&mut self, index: usize, bit: bool) -> Option<bool> {
        let previous: bool = self.get(index)?;
        let mask: u8 = 1 << (index % 8);
        if bit {
            self.bits[index / 8] |= mask;
        } else {
            self.bits[index / 8] &= !mask;
        }
        Some(previous)
    }

    /// Adds the `bit` to the end.
    pub fn push(&mut self, bit: bool) {
        if self.len.is_multiple_of(8) {
            self.bits.push(0);
        }
        let index: usize = self.len;
        self.len += 1;
        self.set(index, bit);
    }

    /// Gets the iterator of the bits.
    pub fn iter(&self) -> impl Iterator<Item = bool> + '_ {
        self.as_encoded().iter()
    }

    /// Gets the bits, 8 to a byte, which is the encoding without its count of unused bits.
    #[must_use]
    pub fn bits(&self) -> &[u8] {
        self.bits.as_slice()
    }

    /// Gets the bitset as an encoded bitset, which borrows its bits.
    pub fn as_encoded(&self) -> EncodedBitSet<'_> {
        EncodedBitSet::from_bits(self.bits.as_slice(), self.len)
    }
}

impl Debug for BitSet {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}
