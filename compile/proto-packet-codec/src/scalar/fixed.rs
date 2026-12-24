use proto_packet::Error;
use proto_packet_tree::FixedType;

/// A fixed-point decimal, whose precision and scale are only known from the schema.
///
/// # Note
/// - The decimal is `scaled / 10^scale`.
#[must_use]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug)]
pub(crate) struct Fixed {
    scaled: i128,
}

impl Fixed {
    //! Construction

    /// Creates the [Fixed].
    ///
    /// Returns `None` if the `scaled` integer has more digits than the `fixed` type.
    pub(crate) fn from_scaled(fixed: FixedType, scaled: i128) -> Option<Self> {
        let limit: u128 = 10u128.pow(u32::from(fixed.precision()));
        (scaled.unsigned_abs() < limit).then_some(Self { scaled })
    }

    /// Creates the [Fixed] of the integer `value`.
    ///
    /// Returns `None` if the decimal has more digits than the `fixed` type.
    pub(crate) fn from_integer(fixed: FixedType, value: i128) -> Option<Self> {
        let scaled: i128 = value.checked_mul(10i128.pow(u32::from(fixed.scale())))?;
        Self::from_scaled(fixed, scaled)
    }
}

impl Fixed {
    //! Bytes

    /// Decodes a decimal of the `fixed` type from its `bytes`.
    ///
    /// # Errors
    /// Returns an error if the `bytes` aren't a valid encoding.
    pub(crate) fn from_bytes(fixed: FixedType, bytes: &[u8]) -> Result<Self, Error> {
        let scaled: i128 = if fixed.is_i64() {
            i128::from(i64::from_le_bytes(Self::exact(bytes)?))
        } else {
            i128::from_le_bytes(Self::exact(bytes)?)
        };
        Self::from_scaled(fixed, scaled).ok_or(Error::InvalidFixed)
    }

    /// Gets the `bytes` as an array.
    ///
    /// # Errors
    /// Returns an error if the `bytes` have another length.
    fn exact<const N: usize>(bytes: &[u8]) -> Result<[u8; N], Error> {
        <[u8; N]>::try_from(bytes).map_err(|_| match bytes.len() {
            actual if actual < N => Error::TooShort {
                expected: N,
                actual,
            },
            actual => Error::TooLong {
                expected: N,
                actual,
            },
        })
    }

    /// Encodes the decimal of the `fixed` type to its bytes.
    pub(crate) fn to_bytes(self, fixed: FixedType) -> Vec<u8> {
        self.scaled.to_le_bytes()[..fixed.size()].to_vec()
    }
}

impl Fixed {
    //! Text

    /// Parses the decimal `text`, which has no more digits after the point than the `fixed` type.
    pub(crate) fn from_text(fixed: FixedType, text: &str) -> Option<Self> {
        let (is_negative, digits): (bool, &str) = match text.strip_prefix('-') {
            Some(digits) => (true, digits),
            None => (false, text),
        };
        let (integer, fraction): (&str, Option<&str>) = match digits.split_once('.') {
            Some((integer, fraction)) => (integer, Some(fraction)),
            None => (digits, None),
        };
        let scale: usize = usize::from(fixed.scale());
        if integer.is_empty()
            || fraction.is_some_and(|digits: &str| digits.is_empty() || digits.len() > scale)
        {
            return None;
        }
        let fraction: &str = fraction.unwrap_or_default();
        let zeros = std::iter::repeat_n(b'0', scale - fraction.len());
        let mut scaled: i128 = 0;
        for digit in integer.bytes().chain(fraction.bytes()).chain(zeros) {
            if !digit.is_ascii_digit() {
                return None;
            }
            scaled = scaled
                .checked_mul(10)?
                .checked_add(i128::from(digit - b'0'))?;
        }
        Self::from_scaled(fixed, if is_negative { -scaled } else { scaled })
    }

    /// Gets the text of the decimal, with every digit after the point of the `fixed` type.
    pub(crate) fn to_text(self, fixed: FixedType) -> String {
        let scale: usize = usize::from(fixed.scale());
        let sign: &str = if self.scaled < 0 { "-" } else { "" };
        let digits: String = format!("{:0>width$}", self.scaled.unsigned_abs(), width = scale + 1);
        let (integer, fraction): (&str, &str) = digits.split_at(digits.len() - scale);
        if fraction.is_empty() {
            format!("{sign}{integer}")
        } else {
            format!("{sign}{integer}.{fraction}")
        }
    }
}
