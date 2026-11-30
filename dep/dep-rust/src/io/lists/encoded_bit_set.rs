use crate::DecodeError;
use crate::types::BitSet;
use std::cmp::Ordering;
use std::fmt::{Debug, Formatter};

/// An encoded bitset.
///
/// # Note
/// - A bitset is its count of unused bits in its last byte, then its bits.
/// - The bits are 8 to a byte, from the least significant bit.
/// - The unused bits are 0.
/// - A bitset without bits has no bytes.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash)]
pub struct EncodedBitSet<'a> {
    bits: &'a [u8],
    len: usize,
}

impl EncodedBitSet<'_> {
    //! Validation

    /// The size of the count of unused bits.
    const UNUSED_SIZE: usize = 1;

    /// Validates the `bytes` of a bitset.
    ///
    /// # Errors
    /// - The count of unused bits is more than 7.
    /// - There are no bits after the count of unused bits.
    /// - An unused bit isn't 0.
    pub fn validate(bytes: &[u8]) -> Result<(), DecodeError> {
        let Some((&unused, bits)) = bytes.split_first() else {
            return Ok(());
        };
        let Some(&last) = bits.last() else {
            return Err(DecodeError::InvalidBitPadding);
        };
        if unused > 7 || (unused > 0 && last >> (8 - unused) != 0) {
            return Err(DecodeError::InvalidBitPadding);
        }
        Ok(())
    }
}

impl<'a> EncodedBitSet<'a> {
    //! Construction

    /// Creates a new encoded bitset with the `bytes`.
    ///
    /// # Errors
    /// Returns an error if the `bytes` are not a valid encoding.
    pub fn new(bytes: &'a [u8]) -> Result<Self, DecodeError> {
        Self::validate(bytes)?;
        Ok(unsafe { Self::new_unchecked(bytes) })
    }

    /// Creates a new encoded bitset with the `bytes`, without validating them.
    ///
    /// # Safety
    /// The `bytes` must be a valid encoding.
    pub const unsafe fn new_unchecked(bytes: &'a [u8]) -> Self {
        match bytes.split_first() {
            Some((&unused, bits)) => Self {
                bits,
                len: 8 * bits.len() - unused as usize,
            },
            None => Self { bits: &[], len: 0 },
        }
    }

    /// Creates the encoded bitset of the `len` bits in the `bits`, whose unused bits are 0.
    pub(crate) const fn from_bits(bits: &'a [u8], len: usize) -> Self {
        Self { bits, len }
    }
}

impl<'a> EncodedBitSet<'a> {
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
        (index < self.len).then(|| self.bits[index / 8] & (1 << (index % 8)) != 0)
    }

    /// Gets the iterator of the bits.
    pub fn iter(&self) -> impl Iterator<Item = bool> + use<'a> {
        let bits: &'a [u8] = self.bits;
        (0..self.len).map(move |index: usize| bits[index / 8] & (1 << (index % 8)) != 0)
    }

    /// Gets the bits, 8 to a byte, which is the encoding without its count of unused bits.
    #[must_use]
    pub const fn bits(&self) -> &'a [u8] {
        self.bits
    }

    /// Gets the length of the encoding.
    #[must_use]
    pub const fn encoded_len(&self) -> usize {
        if self.len == 0 {
            0
        } else {
            Self::UNUSED_SIZE + self.bits.len()
        }
    }

    /// Writes the encoding to the start of the `target`. Returns its length.
    ///
    /// # Safety
    /// The encoding must be within the `target`.
    pub unsafe fn encode_unchecked(&self, target: &mut [u8]) -> usize {
        if self.len == 0 {
            return 0;
        }
        let len: usize = self.encoded_len();
        let target: &mut [u8] = unsafe { target.get_unchecked_mut(..len) };
        target[0] = (8 * self.bits.len() - self.len) as u8;
        target[Self::UNUSED_SIZE..].copy_from_slice(self.bits);
        len
    }

    /// Decodes the bitset.
    pub fn decode(&self) -> BitSet {
        BitSet::from_parts(self.bits.to_vec(), self.len)
    }
}

impl Ord for EncodedBitSet<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.iter().cmp(other.iter())
    }
}

impl PartialOrd for EncodedBitSet<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Debug for EncodedBitSet<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}
