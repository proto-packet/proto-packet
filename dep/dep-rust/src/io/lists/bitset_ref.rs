use crate::Error;
use crate::types::Bitset;
use core::cmp::Ordering;
use core::fmt::{Debug, Formatter};
use core::iter::FusedIterator;

/// An encoded bitset.
///
/// # Note
/// - A bitset is its bits, 8 to a byte from the least significant bit, and then a 1 bit.
/// - The bits after the 1 bit are 0, so the last byte is never 0 and gives the number of bits.
/// - A bitset without bits has no bytes.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct BitsetRef<'a> {
    bytes: &'a [u8],
    len: usize,
}

impl BitsetRef<'_> {
    //! Validation

    /// The most bytes an encoded bitset can have so its bit count fits in `usize`.
    pub(crate) const MAX_BYTES: usize = usize::MAX / 8;

    /// The most bits a bitset can hold so its encoded length is at most [Self::MAX_BYTES].
    pub(crate) const MAX_BITS: usize = Self::MAX_BYTES * 8 - 1;

    /// Validates the `bytes` of a bitset.
    ///
    /// # Errors
    /// - The last byte is 0, so there is no 1 bit after the bits.
    /// - The only byte is the 1 bit, since a bitset without bits has no bytes.
    /// - There are more bits than a `usize` can count.
    pub fn validate(bytes: &[u8]) -> Result<(), Error> {
        let Some(&last) = bytes.last() else {
            return Ok(());
        };
        if last == 0 || bytes == [1] {
            return Err(Error::InvalidBitPadding);
        }
        if bytes.len() > Self::MAX_BYTES {
            return Err(Error::TooLarge);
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
    /// # Note
    /// - The number of bits is the place of the 1 bit, the highest bit of the last byte.
    ///
    /// # Safety
    /// The `bytes` must be a valid encoding.
    pub const unsafe fn new_unchecked(bytes: &'a [u8]) -> Self {
        let len: usize = match bytes.last() {
            Some(last) => 8 * bytes.len() - 1 - last.leading_zeros() as usize,
            None => 0,
        };
        Self { bytes, len }
    }

    /// Creates the encoded bitset of the `len` bits, whose encoding is the `bytes`.
    pub(crate) const fn from_parts(bytes: &'a [u8], len: usize) -> Self {
        Self { bytes, len }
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
        (index < self.len).then(|| self.bytes[index / 8] & (1 << (index % 8)) != 0)
    }

    /// Gets the iterator of the bits.
    pub fn iter(
        &self,
    ) -> impl DoubleEndedIterator<Item = bool> + ExactSizeIterator + FusedIterator + use<'a> {
        let bytes: &'a [u8] = self.bytes;
        (0..self.len).map(move |index: usize| bytes[index / 8] & (1 << (index % 8)) != 0)
    }

    /// Gets the encoded bytes, which are the bits, 8 to a byte, and then a 1 bit.
    #[must_use]
    pub const fn as_bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Gets the length of the encoding.
    #[must_use]
    pub const fn encoded_len(&self) -> usize {
        self.bytes.len()
    }

    /// Gets the length of the encoding of the `len` bits.
    pub(crate) const fn encoded_len_of(len: usize) -> usize {
        if len == 0 { 0 } else { len / 8 + 1 }
    }

    /// Writes the 1 bit after the `len` bits at the `offset`. Returns the offset after the encoding.
    ///
    /// # Note
    /// - The 1 bit is in a byte of its own after a whole number of bytes of bits.
    ///
    /// # Safety
    /// The `len` must not be 0, and the bits must be written and within the `bytes`.
    pub(crate) unsafe fn encode_marker_unchecked(
        len: usize,
        bytes: &mut [u8],
        offset: usize,
    ) -> usize {
        debug_assert!(len > 0);

        let index: usize = offset + len / 8;
        let marker: u8 = 1 << (len % 8);
        let byte: &mut u8 = unsafe { bytes.get_unchecked_mut(index) };
        if len.is_multiple_of(8) {
            *byte = marker;
        } else {
            *byte |= marker;
        }
        index + 1
    }

    /// Writes the encoding to the start of the `target`. Returns its length.
    ///
    /// # Safety
    /// The encoding must be within the `target`.
    pub unsafe fn encode_unchecked(&self, target: &mut [u8]) -> usize {
        let len: usize = self.bytes.len();
        unsafe { target.get_unchecked_mut(..len) }.copy_from_slice(self.bytes);
        len
    }

    /// Decodes the bitset.
    pub fn decode(&self) -> Bitset {
        Bitset::from_parts(self.bytes.to_vec(), self.len)
    }
}

impl AsRef<[u8]> for BitsetRef<'_> {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self.bytes
    }
}

impl Debug for BitsetRef<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}
