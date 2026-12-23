use crate::Error;
use crate::io::BigIntRef;
use crate::types::BigUint;
use alloc::vec::Vec;
use core::cmp::Ordering;
use core::fmt::{Debug, Display, Formatter};
use core::str::FromStr;

/// A signed integer of any size.
///
/// # Note
/// - It is kept as its encoding, its fewest little-endian two's complement bytes.
/// - So 0 has no bytes, and it is borrowed as a [BigIntRef] as is.
/// - Its bytes are those of `num-bigint`'s `to_signed_bytes_le`, except that 0 has none.
/// - It is ordered by number.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Default)]
pub struct BigInt {
    bytes: Vec<u8>,
}

impl BigInt {
    //! Construction

    /// Creates the integer 0.
    pub const fn new() -> Self {
        Self { bytes: Vec::new() }
    }

    /// Creates the integer of the little-endian two's complement `bytes`.
    ///
    /// # Note
    /// - The `bytes` can have more than the fewest bytes, which are removed.
    pub fn from_signed_bytes(bytes: &[u8]) -> Self {
        let mut bytes: Vec<u8> = bytes.to_vec();
        while let [.., before, last] = bytes.as_slice() {
            let is_sign: bool = match *last {
                0x00 => *before & 0x80 != 0,
                0xFF => *before & 0x80 == 0,
                _ => true,
            };
            if is_sign {
                break;
            }
            bytes.pop();
        }
        if bytes == [0] {
            bytes.clear();
        }
        Self { bytes }
    }

    /// Creates the integer of its encoded `bytes`.
    ///
    /// # Errors
    /// Returns an error if the `bytes` aren't the fewest bytes of their integer.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, Error> {
        BigIntRef::validate(bytes.as_slice())?;
        Ok(Self { bytes })
    }

    /// Creates the integer of its encoded `bytes`, without validating them.
    ///
    /// # Safety
    /// The `bytes` must be the fewest bytes of their integer.
    pub unsafe fn from_bytes_unchecked(bytes: Vec<u8>) -> Self {
        debug_assert!(BigIntRef::is_minimal(bytes.as_slice()));

        Self { bytes }
    }

    /// Creates the integer of the `magnitude` and the sign.
    pub(crate) fn from_magnitude(negative: bool, magnitude: &BigUint) -> Self {
        let mut bytes: Vec<u8> = magnitude.to_le_bytes();
        bytes.push(0);
        if negative {
            let mut carry: bool = true;
            for byte in &mut bytes {
                let (sum, next): (u8, bool) = (!*byte).overflowing_add(u8::from(carry));
                *byte = sum;
                carry = next;
            }
        }
        Self::from_signed_bytes(bytes.as_slice())
    }
}

/// Implements `From` for each primitive integer, by its bytes.
macro_rules! impl_from_int {
    ($($int:ty => $wide:ty),*) => {
        $(
            impl From<$int> for BigInt {
                fn from(value: $int) -> Self {
                    Self::from_signed_bytes(&<$wide>::from(value).to_le_bytes())
                }
            }
        )*
    };
}

impl_from_int!(
    i8 => i16, i16 => i32, i32 => i64, i64 => i128, i128 => i128,
    u8 => i16, u16 => i32, u32 => i64, u64 => i128
);

impl From<u128> for BigInt {
    fn from(value: u128) -> Self {
        let mut bytes: [u8; 17] = [0; 17];
        bytes[..16].copy_from_slice(&value.to_le_bytes());
        Self::from_signed_bytes(&bytes)
    }
}

impl Ord for BigInt {
    fn cmp(&self, other: &Self) -> Ordering {
        self.as_encoded().cmp(&other.as_encoded())
    }
}

impl PartialOrd for BigInt {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl BigInt {
    //! Properties

    /// Gets the encoded bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        self.bytes.as_slice()
    }

    /// Gets the encoded integer, borrowed from this one.
    pub fn as_encoded(&self) -> BigIntRef<'_> {
        unsafe { BigIntRef::new_unchecked(self.bytes.as_slice()) }
    }

    /// Checks if the integer is less than 0.
    #[must_use]
    pub fn is_negative(&self) -> bool {
        self.as_encoded().is_negative()
    }

    /// Checks if the integer is 0.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Gets the integer as an `i128`, if it fits.
    #[must_use]
    pub fn to_i128(&self) -> Option<i128> {
        self.as_encoded().to_i128()
    }

    /// Gets the integer as a `u128`, if it fits.
    #[must_use]
    pub fn to_u128(&self) -> Option<u128> {
        self.as_encoded().to_u128()
    }

    /// Gets the integer as an `i64`, if it fits.
    #[must_use]
    pub fn to_i64(&self) -> Option<i64> {
        self.as_encoded().to_i64()
    }

    /// Gets the integer as a `u64`, if it fits.
    #[must_use]
    pub fn to_u64(&self) -> Option<u64> {
        self.as_encoded().to_u64()
    }
}

impl BigInt {
    //! Text

    /// Parses the decimal `text` of an integer. (ex: `-123`)
    ///
    /// # Note
    /// - The text is an optional `-` and digits.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        let (negative, digits): (bool, &str) = match text.strip_prefix('-') {
            Some(digits) => (true, digits),
            None => (false, text),
        };
        if digits.is_empty() || !digits.bytes().all(|byte: u8| byte.is_ascii_digit()) {
            return None;
        }
        let magnitude: BigUint = BigUint::from_digits(digits.as_bytes());
        Some(Self::from_magnitude(negative, &magnitude))
    }
}

impl FromStr for BigInt {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::from_text(text).ok_or(Error::InvalidBigInt)
    }
}

impl Debug for BigInt {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        Display::fmt(&self.as_encoded(), f)
    }
}

impl Display for BigInt {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        Display::fmt(&self.as_encoded(), f)
    }
}
