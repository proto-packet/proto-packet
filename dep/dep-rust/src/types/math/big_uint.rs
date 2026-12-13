use std::cmp::Ordering;

/// An unsigned integer of any size, for the exact math of the decimal text of large types.
///
/// # Note
/// - The limbs are little-endian, & the last one is never 0, so 0 has no limbs.
/// - It is slow, so it is only for text, never for the encoding.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug, Default)]
pub(crate) struct BigUint {
    limbs: Vec<u32>,
}

impl BigUint {
    //! Construction

    /// Creates the integer with the `value`.
    pub(crate) fn from_u128(value: u128) -> Self {
        let mut limbs: Vec<u32> = Vec::default();
        let mut rest: u128 = value;
        while rest != 0 {
            limbs.push(rest as u32);
            rest >>= 32;
        }
        Self { limbs }
    }

    /// Creates the integer with the little-endian `bytes`.
    pub(crate) fn from_le_bytes(bytes: &[u8]) -> Self {
        let mut limbs: Vec<u32> = bytes
            .chunks(4)
            .map(|chunk: &[u8]| {
                let mut limb: [u8; 4] = [0; 4];
                limb[..chunk.len()].copy_from_slice(chunk);
                u32::from_le_bytes(limb)
            })
            .collect();
        Self::trim(&mut limbs);
        Self { limbs }
    }

    /// Removes the zero limbs at the end of the `limbs`.
    fn trim(limbs: &mut Vec<u32>) {
        while limbs.last() == Some(&0) {
            limbs.pop();
        }
    }
}

impl Ord for BigUint {
    fn cmp(&self, other: &Self) -> Ordering {
        self.limbs
            .len()
            .cmp(&other.limbs.len())
            .then_with(|| self.limbs.iter().rev().cmp(other.limbs.iter().rev()))
    }
}

impl PartialOrd for BigUint {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl BigUint {
    //! Properties

    /// Checks if the integer is 0.
    #[must_use]
    pub(crate) fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    /// Gets the number of bits up to the highest 1 bit, which is 0 for 0.
    #[must_use]
    pub(crate) fn bit_len(&self) -> u64 {
        match self.limbs.last() {
            Some(last) => self.limbs.len() as u64 * 32 - u64::from(last.leading_zeros()),
            None => 0,
        }
    }

    /// Gets the little-endian bytes, with no zero bytes at the end.
    #[must_use]
    pub(crate) fn to_le_bytes(&self) -> Vec<u8> {
        let mut bytes: Vec<u8> = self
            .limbs
            .iter()
            .flat_map(|limb: &u32| limb.to_le_bytes())
            .collect();
        while bytes.last() == Some(&0) {
            bytes.pop();
        }
        bytes
    }
}

impl BigUint {
    //! Math

    /// Multiplies the integer by the `factor` & adds the `addend`.
    pub(crate) fn mul_add_small(&mut self, factor: u32, addend: u32) {
        let mut carry: u64 = u64::from(addend);
        for limb in &mut self.limbs {
            let product: u64 = u64::from(*limb) * u64::from(factor) + carry;
            *limb = product as u32;
            carry = product >> 32;
        }
        if carry != 0 {
            self.limbs.push(carry as u32);
        }
        Self::trim(&mut self.limbs);
    }

    /// Multiplies the integer by `10` to the power of `exp`.
    pub(crate) fn mul_pow10(&mut self, exp: u32) {
        let mut rest: u32 = exp;
        while rest >= 9 {
            self.mul_add_small(1_000_000_000, 0);
            rest -= 9;
        }
        self.mul_add_small(10u32.pow(rest), 0);
    }

    /// Divides the integer by the `divisor`. Returns the remainder.
    ///
    /// # Note
    /// - The `divisor` must not be 0.
    pub(crate) fn div_rem_small(&mut self, divisor: u32) -> u32 {
        debug_assert_ne!(divisor, 0);

        let mut rem: u64 = 0;
        for limb in self.limbs.iter_mut().rev() {
            let value: u64 = (rem << 32) | u64::from(*limb);
            *limb = (value / u64::from(divisor)) as u32;
            rem = value % u64::from(divisor);
        }
        Self::trim(&mut self.limbs);
        rem as u32
    }

    /// Shifts the integer left by the `bits`.
    pub(crate) fn shl(&mut self, bits: u64) {
        if self.is_zero() {
            return;
        }
        let limbs: usize = (bits / 32) as usize;
        let bits: u32 = (bits % 32) as u32;
        if bits != 0 {
            let mut carry: u32 = 0;
            for limb in &mut self.limbs {
                let next: u32 = *limb >> (32 - bits);
                *limb = (*limb << bits) | carry;
                carry = next;
            }
            if carry != 0 {
                self.limbs.push(carry);
            }
        }
        self.limbs.splice(0..0, std::iter::repeat_n(0, limbs));
    }

    /// Subtracts the `other` integer.
    ///
    /// # Note
    /// - The `other` integer must not be more than this one.
    pub(crate) fn sub_assign(&mut self, other: &Self) {
        debug_assert!(*other <= *self);

        let mut borrow: bool = false;
        for (index, limb) in self.limbs.iter_mut().enumerate() {
            let subtrahend: u32 = other.limbs.get(index).copied().unwrap_or(0);
            if index >= other.limbs.len() && !borrow {
                break;
            }
            let (value, first): (u32, bool) = limb.overflowing_sub(subtrahend);
            let (value, second): (u32, bool) = value.overflowing_sub(u32::from(borrow));
            *limb = value;
            borrow = first || second;
        }
        Self::trim(&mut self.limbs);
    }

    /// Divides the integer by the `divisor`. Returns the quotient & leaves the remainder.
    ///
    /// # Note
    /// - The `divisor` must not be 0, & the quotient must be less than `2^128`.
    /// - It is a long division of one bit at a time, which is fast for a short quotient.
    pub(crate) fn div_rem(&mut self, divisor: &Self) -> u128 {
        debug_assert!(!divisor.is_zero());

        if *self < *divisor {
            return 0;
        }
        let shift: u64 = self.bit_len() - divisor.bit_len();
        debug_assert!(shift < 128);

        let mut quotient: u128 = 0;
        let mut shifted: Self = divisor.clone();
        shifted.shl(shift);
        for bit in (0..=shift).rev() {
            if *self >= shifted {
                self.sub_assign(&shifted);
                quotient |= 1 << bit;
            }
            shifted.shr1();
        }
        quotient
    }

    /// Shifts the integer right by one bit.
    fn shr1(&mut self) {
        let mut carry: u32 = 0;
        for limb in self.limbs.iter_mut().rev() {
            let next: u32 = *limb << 31;
            *limb = (*limb >> 1) | carry;
            carry = next;
        }
        Self::trim(&mut self.limbs);
    }
}

impl BigUint {
    //! Decimal Text

    /// Parses the decimal `digits`, which must all be ASCII digits.
    pub(crate) fn from_digits(digits: &[u8]) -> Self {
        let mut value: Self = Self::default();
        for chunk in digits.chunks(9) {
            let part: u32 = chunk.iter().fold(0, |part: u32, digit: &u8| {
                part * 10 + u32::from(digit - b'0')
            });
            value.mul_add_small(10u32.pow(chunk.len() as u32), part);
        }
        value
    }

    /// Gets the decimal text, with no leading zeros.
    #[must_use]
    pub(crate) fn to_digits(&self) -> String {
        let mut rest: Self = self.clone();
        let mut parts: Vec<u32> = Vec::default();
        while !rest.is_zero() {
            parts.push(rest.div_rem_small(1_000_000_000));
        }
        let mut text: String = parts.last().map_or("0".to_string(), u32::to_string);
        for part in parts.iter().rev().skip(1) {
            text.push_str(format!("{part:09}").as_str());
        }
        text
    }
}
