use crate::Error;
use crate::types::BigInt;
use crate::types::BigUint;
use alloc::vec::Vec;
use core::cmp::Ordering;
use core::fmt::{Debug, Display, Formatter};

/// An encoded `bigint`.
///
/// # Note
/// - A `bigint` is its fewest little-endian two's complement bytes.
/// - So 0 has no bytes, and the last byte is only `0x00` or `0xFF` when it holds the sign.
/// - The bytes of each integer are one encoding, so equal integers have equal bytes.
/// - It is ordered by number.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct BigIntRef<'a> {
    bytes: &'a [u8],
}

impl BigIntRef<'_> {
    //! Validation

    /// Checks if the `bytes` are the fewest bytes of their integer.
    ///
    /// # Note
    /// - A last byte of `0x00` is only needed after a byte whose high bit is set.
    /// - A last byte of `0xFF` is only needed after a byte whose high bit isn't set.
    /// - A lone `0x00` is 0, which has no bytes.
    #[must_use]
    pub const fn is_minimal(bytes: &[u8]) -> bool {
        match bytes {
            [] => true,
            [last] => *last != 0,
            [.., before, last] => match *last {
                0x00 => *before & 0x80 != 0,
                0xFF => *before & 0x80 == 0,
                _ => true,
            },
        }
    }

    /// Validates the `bytes` of a `bigint`.
    ///
    /// # Errors
    /// Returns an error if the `bytes` aren't the fewest bytes of their integer.
    pub const fn validate(bytes: &[u8]) -> Result<(), Error> {
        if Self::is_minimal(bytes) {
            Ok(())
        } else {
            Err(Error::InvalidBigInt)
        }
    }
}

impl<'a> BigIntRef<'a> {
    //! Construction

    /// Creates a new encoded `bigint` with the `bytes`.
    ///
    /// # Errors
    /// Returns an error if the `bytes` aren't the fewest bytes of their integer.
    pub const fn new(bytes: &'a [u8]) -> Result<Self, Error> {
        match Self::validate(bytes) {
            Ok(()) => Ok(Self { bytes }),
            Err(error) => Err(error),
        }
    }

    /// Creates a new encoded `bigint` with the `bytes`, without validating them.
    ///
    /// # Safety
    /// The `bytes` must be the fewest bytes of their integer.
    pub const unsafe fn new_unchecked(bytes: &'a [u8]) -> Self {
        debug_assert!(Self::is_minimal(bytes));

        Self { bytes }
    }
}

impl Ord for BigIntRef<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        let negative: bool = self.is_negative();
        match (negative, other.is_negative()) {
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            _ => {
                let len: Ordering = self.bytes.len().cmp(&other.bytes.len());
                let len: Ordering = if negative { len.reverse() } else { len };
                len.then_with(|| self.bytes.iter().rev().cmp(other.bytes.iter().rev()))
            }
        }
    }
}

impl PartialOrd for BigIntRef<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<'a> BigIntRef<'a> {
    //! Properties

    /// Gets the encoded bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Checks if the integer is less than 0.
    #[must_use]
    pub const fn is_negative(&self) -> bool {
        match self.bytes.last() {
            Some(last) => *last & 0x80 != 0,
            None => false,
        }
    }

    /// Checks if the integer is 0.
    #[must_use]
    pub const fn is_zero(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Gets the integer as an `i128`, if it fits.
    #[must_use]
    pub fn to_i128(&self) -> Option<i128> {
        if self.bytes.len() > 16 {
            return None;
        }
        let fill: u8 = if self.is_negative() { 0xFF } else { 0x00 };
        let mut bytes: [u8; 16] = [fill; 16];
        bytes[..self.bytes.len()].copy_from_slice(self.bytes);
        Some(i128::from_le_bytes(bytes))
    }

    /// Gets the integer as a `u128`, if it fits.
    #[must_use]
    pub fn to_u128(&self) -> Option<u128> {
        let bytes: &[u8] = match self.bytes {
            [rest @ .., 0x00] => rest,
            bytes => bytes,
        };
        if self.is_negative() || bytes.len() > 16 {
            return None;
        }
        let mut value: [u8; 16] = [0; 16];
        value[..bytes.len()].copy_from_slice(bytes);
        Some(u128::from_le_bytes(value))
    }

    /// Gets the integer as an `i64`, if it fits.
    #[must_use]
    pub fn to_i64(&self) -> Option<i64> {
        self.to_i128()
            .and_then(|value: i128| i64::try_from(value).ok())
    }

    /// Gets the integer as a `u64`, if it fits.
    #[must_use]
    pub fn to_u64(&self) -> Option<u64> {
        self.to_u128()
            .and_then(|value: u128| u64::try_from(value).ok())
    }

    /// Gets the magnitude of the integer.
    pub(crate) fn magnitude(&self) -> BigUint {
        if !self.is_negative() {
            return BigUint::from_le_bytes(self.bytes);
        }
        let mut bytes: Vec<u8> = self.bytes.iter().map(|byte: &u8| !byte).collect();
        for byte in &mut bytes {
            let (sum, carry): (u8, bool) = byte.overflowing_add(1);
            *byte = sum;
            if !carry {
                break;
            }
        }
        BigUint::from_le_bytes(bytes.as_slice())
    }
}

impl BigIntRef<'_> {
    //! Encoding

    /// Gets the encoded length.
    #[must_use]
    pub const fn encoded_len(&self) -> usize {
        self.bytes.len()
    }

    /// Encodes the integer to the `target`. Returns the encoded length.
    ///
    /// # Safety
    /// The `target` must be at least the encoded length.
    pub unsafe fn encode_unchecked(&self, target: &mut [u8]) -> usize {
        debug_assert!(self.bytes.len() <= target.len());

        unsafe { target.get_unchecked_mut(..self.bytes.len()) }.copy_from_slice(self.bytes);
        self.bytes.len()
    }

    /// Decodes the integer.
    pub fn decode(&self) -> BigInt {
        unsafe { BigInt::from_bytes_unchecked(self.bytes.to_vec()) }
    }
}

impl AsRef<[u8]> for BigIntRef<'_> {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self.bytes
    }
}

impl Debug for BigIntRef<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        Display::fmt(self, f)
    }
}

impl Display for BigIntRef<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        if self.is_negative() {
            f.write_str("-")?;
        }
        f.write_str(self.magnitude().to_digits().as_str())
    }
}
