use crate::Error;
use crate::types::Bitset;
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
pub struct BitsetRef<'a> {
    bits: &'a [u8],
    len: usize,
}

impl BitsetRef<'_> {
    //! Layout

    /// The size of the count of unused bits.
    const UNUSED_SIZE: usize = 1;
}

impl BitsetRef<'_> {
    //! Validation

    /// Validates the `bytes` of a bitset.
    ///
    /// # Errors
    /// - The count of unused bits is more than 7.
    /// - There are no bits after the count of unused bits.
    /// - An unused bit isn't 0.
    /// - There are more bits than a `usize` can count.
    pub fn validate(bytes: &[u8]) -> Result<(), Error> {
        let Some((&unused, bits)) = bytes.split_first() else {
            return Ok(());
        };
        let Some(&last) = bits.last() else {
            return Err(Error::InvalidBitPadding);
        };
        if bits.len() > usize::MAX / 8 {
            return Err(Error::TooLarge);
        }
        if unused > 7 || (unused > 0 && last >> (8 - unused) != 0) {
            return Err(Error::InvalidBitPadding);
        }
        Ok(())
    }
}

impl<'a> BitsetRef<'a> {
    //! Construction

    /// Creates a new encoded bitset with the `bytes`.
    ///
    /// # Errors
    /// Returns an error if the `bytes` are not a valid encoding.
    pub fn new(bytes: &'a [u8]) -> Result<Self, Error> {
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

impl Ord for BitsetRef<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.iter().cmp(other.iter())
    }
}

impl PartialOrd for BitsetRef<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<'a> BitsetRef<'a> {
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
    pub fn decode(&self) -> Bitset {
        Bitset::from_parts(self.bits.to_vec(), self.len)
    }
}

impl Debug for BitsetRef<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}
