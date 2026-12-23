use alloc::format;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;

/// An unsigned integer of any size, for the exact math of the decimal text of large types.
///
/// # Note
/// - The limbs are little-endian, and the last one is never 0, so 0 has no limbs.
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

    /// Multiplies the integer by the `factor` and adds the `addend`.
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
        if self.is_zero() || exp == 0 {
            return;
        }
        if exp <= 36 {
            let mut rest: u32 = exp;
            while rest >= 9 {
                self.mul_add_small(1_000_000_000, 0);
                rest -= 9;
            }
            if rest > 0 {
                self.mul_add_small(10u32.pow(rest), 0);
            }
            return;
        }
        *self = self.mul(&Self::pow10(exp));
    }

    /// Computes `10` to the power of `exp` by binary exponentiation.
    pub(crate) fn pow10(exp: u32) -> Self {
        if exp <= 38 {
            return Self::from_u128(10u128.pow(exp));
        }
        let mut result: Self = Self::from_u128(1);
        let mut base: Self = Self::from_u128(10);
        let mut rest: u32 = exp;
        while rest > 0 {
            if rest & 1 == 1 {
                result = result.mul(&base);
            }
            rest >>= 1;
            if rest > 0 {
                base = base.mul(&base);
            }
        }
        result
    }

    /// Adds the `other` integer to this one.
    pub(crate) fn add_assign(&mut self, other: &Self) {
        self.add_shifted(other, 0);
    }

    /// Adds `other * (2^32)^shift` to this integer.
    fn add_shifted(&mut self, other: &Self, shift: usize) {
        if other.is_zero() {
            return;
        }
        let needed: usize = shift + other.limbs.len();
        if self.limbs.len() < needed {
            self.limbs.resize(needed, 0);
        }
        let mut carry: u64 = 0;
        for (index, &limb) in other.limbs.iter().enumerate() {
            let pos: usize = shift + index;
            let sum: u64 = u64::from(self.limbs[pos]) + u64::from(limb) + carry;
            self.limbs[pos] = sum as u32;
            carry = sum >> 32;
        }
        let mut pos: usize = shift + other.limbs.len();
        while carry != 0 {
            if pos == self.limbs.len() {
                self.limbs.push(carry as u32);
                break;
            }
            let sum: u64 = u64::from(self.limbs[pos]) + carry;
            self.limbs[pos] = sum as u32;
            carry = sum >> 32;
            pos += 1;
        }
    }

    /// Multiplies this integer by the `other` integer using Karatsuba for large inputs.
    pub(crate) fn mul(&self, other: &Self) -> Self {
        if self.is_zero() || other.is_zero() {
            return Self::default();
        }
        const KARATSUBA_THRESHOLD: usize = 32;
        if self.limbs.len().min(other.limbs.len()) < KARATSUBA_THRESHOLD {
            return Self::mul_schoolbook(self.limbs.as_slice(), other.limbs.as_slice());
        }
        let half: usize = self.limbs.len().max(other.limbs.len()) / 2;
        let (a0, a1): (Self, Self) = self.split_limbs(half);
        let (b0, b1): (Self, Self) = other.split_limbs(half);
        let z0: Self = a0.mul(&b0);
        let z2: Self = a1.mul(&b1);
        let mut a_sum: Self = a0;
        a_sum.add_assign(&a1);
        let mut b_sum: Self = b0;
        b_sum.add_assign(&b1);
        let mut z1: Self = a_sum.mul(&b_sum);
        z1.sub_assign(&z0);
        z1.sub_assign(&z2);
        let mut result: Self = z0;
        result.add_shifted(&z1, half);
        result.add_shifted(&z2, half * 2);
        Self::trim(&mut result.limbs);
        result
    }

    /// Multiplies two limb slices by schoolbook multiplication.
    fn mul_schoolbook(a: &[u32], b: &[u32]) -> Self {
        let mut limbs: Vec<u32> = vec![0; a.len() + b.len()];
        for (i, &ai) in a.iter().enumerate() {
            let mut carry: u64 = 0;
            let ai: u64 = u64::from(ai);
            for (j, &bj) in b.iter().enumerate() {
                let prod: u64 = u64::from(limbs[i + j]) + ai * u64::from(bj) + carry;
                limbs[i + j] = prod as u32;
                carry = prod >> 32;
            }
            limbs[i + b.len()] = carry as u32;
        }
        Self::trim(&mut limbs);
        Self { limbs }
    }

    /// Splits the integer into its low `half` limbs and its high limbs.
    fn split_limbs(&self, half: usize) -> (Self, Self) {
        let split: usize = half.min(self.limbs.len());
        let mut lo: Vec<u32> = self.limbs[..split].to_vec();
        let mut hi: Vec<u32> = self.limbs[split..].to_vec();
        Self::trim(&mut lo);
        Self::trim(&mut hi);
        (Self { limbs: lo }, Self { limbs: hi })
    }

    /// Shifts right by `limb_shift` whole 32-bit limbs.
    fn shr_limbs(&self, limb_shift: usize) -> Self {
        if limb_shift >= self.limbs.len() {
            return Self::default();
        }
        Self {
            limbs: self.limbs[limb_shift..].to_vec(),
        }
    }

    /// Shifts left by `limb_shift` whole 32-bit limbs.
    fn shl_limbs(&self, limb_shift: usize) -> Self {
        if self.is_zero() || limb_shift == 0 {
            return self.clone();
        }
        let mut limbs: Vec<u32> = Vec::with_capacity(limb_shift + self.limbs.len());
        limbs.resize(limb_shift, 0);
        limbs.extend_from_slice(self.limbs.as_slice());
        Self { limbs }
    }

    /// Creates `(2^32)^limbs`.
    fn base_pow(limbs: usize) -> Self {
        let mut out: Vec<u32> = vec![0; limbs + 1];
        out[limbs] = 1;
        Self { limbs: out }
    }

    /// Shifts right by `bits` bits, where `bits < 32`.
    fn shr_small(&mut self, bits: u32) {
        if bits == 0 || self.is_zero() {
            return;
        }
        let mut carry: u32 = 0;
        for limb in self.limbs.iter_mut().rev() {
            let next: u32 = *limb << (32 - bits);
            *limb = (*limb >> bits) | carry;
            carry = next;
        }
        Self::trim(&mut self.limbs);
    }

    /// Divides this integer by the non-zero `divisor`. Returns `(quotient, remainder)`.
    pub(crate) fn div_rem_big(&self, divisor: &Self) -> (Self, Self) {
        debug_assert!(!divisor.is_zero());

        if *self < *divisor {
            return (Self::default(), self.clone());
        }
        if divisor.limbs.len() == 1 {
            let mut q: Self = self.clone();
            let rem: u32 = q.div_rem_small(divisor.limbs[0]);
            return (q, Self::from_u128(u128::from(rem)));
        }
        const NEWTON_THRESHOLD: usize = 32;
        if divisor.limbs.len() <= NEWTON_THRESHOLD
            || self.limbs.len() <= divisor.limbs.len() + NEWTON_THRESHOLD
        {
            return self.div_rem_knuth(divisor);
        }
        self.div_rem_newton(divisor)
    }

    /// Divides this integer by the `divisor` (at least 2 limbs) using Knuth Algorithm D.
    fn div_rem_knuth(&self, divisor: &Self) -> (Self, Self) {
        let n: usize = divisor.limbs.len();
        let m: usize = self.limbs.len() - n;
        let shift: u32 = divisor.limbs[n - 1].leading_zeros();

        let mut u: Self = self.clone();
        let mut v: Self = divisor.clone();
        if shift > 0 {
            u.shl(u64::from(shift));
            v.shl(u64::from(shift));
        }
        u.limbs.resize(m + n + 1, 0);

        let vn1: u64 = u64::from(v.limbs[n - 1]);
        let vn2: u64 = u64::from(v.limbs[n - 2]);
        let mut q: Vec<u32> = vec![0; m + 1];

        for j in (0..=m).rev() {
            let top: u64 = (u64::from(u.limbs[j + n]) << 32) | u64::from(u.limbs[j + n - 1]);
            let mut q_hat: u64 = (top / vn1).min(u64::from(u32::MAX));
            let mut r_hat: u64 = top - q_hat * vn1;
            while r_hat <= u64::from(u32::MAX)
                && q_hat * vn2 > ((r_hat << 32) | u64::from(u.limbs[j + n - 2]))
            {
                q_hat -= 1;
                r_hat += vn1;
            }

            let mut borrow: u64 = 0;
            for i in 0..n {
                let prod: u64 = q_hat * u64::from(v.limbs[i]) + borrow;
                let lo: u32 = prod as u32;
                let (diff, underflow): (u32, bool) = u.limbs[j + i].overflowing_sub(lo);
                u.limbs[j + i] = diff;
                borrow = (prod >> 32) + u64::from(underflow);
            }
            let (diff, underflow): (u32, bool) = u.limbs[j + n].overflowing_sub(borrow as u32);
            u.limbs[j + n] = diff;

            if underflow {
                q_hat -= 1;
                let mut carry: u64 = 0;
                for i in 0..n {
                    let sum: u64 = u64::from(u.limbs[j + i]) + u64::from(v.limbs[i]) + carry;
                    u.limbs[j + i] = sum as u32;
                    carry = sum >> 32;
                }
                u.limbs[j + n] = u.limbs[j + n].wrapping_add(carry as u32);
            }
            q[j] = q_hat as u32;
        }

        Self::trim(&mut q);
        u.limbs.truncate(n);
        Self::trim(&mut u.limbs);
        u.shr_small(shift);
        (Self { limbs: q }, u)
    }

    /// Computes `floor((2^32)^(2 * n) / d)` for a normalized `n`-limb divisor `d`.
    fn reciprocal(d: &Self) -> Self {
        let n: usize = d.limbs.len();
        if n <= 32 {
            let (q, _): (Self, Self) = Self::base_pow(2 * n).div_rem_knuth(d);
            return q;
        }
        let k: usize = n / 2 + 1;
        let mut d_hi: Self = d.shr_limbs(n - k);
        d_hi.add_assign(&Self::from_u128(1));
        let x_hi: Self = if d_hi.limbs.len() > k {
            Self::base_pow(k)
        } else {
            Self::reciprocal(&d_hi)
        };
        let t: Self = d.mul(&x_hi);
        let mut two: Self = Self::base_pow(n + k);
        two.shl(1);
        two.sub_assign(&t);
        let mut x: Self = x_hi.mul(&two).shr_limbs(2 * k);
        let base_2n: Self = Self::base_pow(2 * n);
        let mut prod: Self = d.mul(&x);
        while prod > base_2n {
            x.sub_assign(&Self::from_u128(1));
            prod.sub_assign(d);
        }
        let mut rem: Self = base_2n;
        rem.sub_assign(&prod);
        while rem >= *d {
            rem.sub_assign(d);
            x.add_assign(&Self::from_u128(1));
        }
        x
    }

    /// Divides this integer by a large `divisor` using a Newton reciprocal.
    fn div_rem_newton(&self, divisor: &Self) -> (Self, Self) {
        let n: usize = divisor.limbs.len();
        let shift: u32 = divisor.limbs[n - 1].leading_zeros();
        let mut u: Self = self.clone();
        let mut v: Self = divisor.clone();
        if shift > 0 {
            u.shl(u64::from(shift));
            v.shl(u64::from(shift));
        }
        let inv: Self = Self::reciprocal(&v);
        let mut q: Self = Self::default();
        let mut rem: Self = Self::default();
        let blocks: usize = u.limbs.len().div_ceil(n);
        for block in (0..blocks).rev() {
            let start: usize = block * n;
            let end: usize = (start + n).min(u.limbs.len());
            let mut chunk: Self = rem.shl_limbs(end - start);
            let mut low: Vec<u32> = u.limbs[start..end].to_vec();
            Self::trim(&mut low);
            chunk.add_assign(&Self { limbs: low });
            let (q_block, r_block): (Self, Self) = Self::div_rem_with_inv(&chunk, &v, &inv);
            q = q.shl_limbs(end - start);
            q.add_assign(&q_block);
            rem = r_block;
        }
        rem.shr_small(shift);
        (q, rem)
    }

    /// Divides `a` by normalized `v` using its precomputed reciprocal `inv`.
    fn div_rem_with_inv(a: &Self, v: &Self, inv: &Self) -> (Self, Self) {
        if *a < *v {
            return (Self::default(), a.clone());
        }
        let n: usize = v.limbs.len();
        let mut q: Self = a.mul(inv).shr_limbs(2 * n);
        let mut prod: Self = q.mul(v);
        while prod > *a {
            q.sub_assign(&Self::from_u128(1));
            prod.sub_assign(v);
        }
        let mut rem: Self = a.clone();
        rem.sub_assign(&prod);
        while rem >= *v {
            rem.sub_assign(v);
            q.add_assign(&Self::from_u128(1));
        }
        (q, rem)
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
        self.limbs.splice(0..0, core::iter::repeat_n(0, limbs));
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

    /// Divides the integer by the `divisor`. Returns the quotient and leaves the remainder.
    ///
    /// # Note
    /// - The `divisor` must not be 0, and the quotient must be less than `2^128`.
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
        let start: usize = digits
            .iter()
            .position(|digit: &u8| *digit != b'0')
            .unwrap_or(digits.len());
        let digits: &[u8] = &digits[start..];
        if digits.len() <= 256 {
            return Self::from_digits_small(digits);
        }
        let mut powers: Vec<(usize, Self)> = Vec::new();
        let mut step: usize = 128;
        let mut pow: Self = Self::pow10(step as u32);
        while step < digits.len() {
            powers.push((step, pow.clone()));
            step *= 2;
            if step < digits.len() {
                pow = pow.mul(&pow);
            }
        }
        Self::from_digits_dc(digits, powers.as_slice())
    }

    /// Parses up to a small run of ASCII decimal `digits` by chunks of 9.
    fn from_digits_small(digits: &[u8]) -> Self {
        let mut value: Self = Self::default();
        for chunk in digits.chunks(9) {
            let part: u32 = chunk.iter().fold(0, |part: u32, digit: &u8| {
                part * 10 + u32::from(digit - b'0')
            });
            value.mul_add_small(10u32.pow(chunk.len() as u32), part);
        }
        value
    }

    /// Parses ASCII decimal `digits` by divide and conquer using precomputed `powers` of 10.
    fn from_digits_dc(digits: &[u8], powers: &[(usize, Self)]) -> Self {
        if digits.len() <= 256 {
            return Self::from_digits_small(digits);
        }
        let (step, pow): &(usize, Self) = powers
            .iter()
            .rev()
            .find(|(step, _): &&(usize, Self)| *step < digits.len())
            .unwrap();
        let (hi, lo): (&[u8], &[u8]) = digits.split_at(digits.len() - *step);
        let mut value: Self = Self::from_digits_dc(hi, powers).mul(pow);
        value.add_assign(&Self::from_digits_dc(lo, powers));
        value
    }

    /// Gets the decimal text, with no leading zeros.
    #[must_use]
    pub(crate) fn to_digits(&self) -> String {
        if self.limbs.len() <= 32 {
            return self.to_digits_small();
        }
        let approx_digits: usize =
            ((self.bit_len() as f64) * core::f64::consts::LOG10_2) as usize + 2;
        let mut powers: Vec<(usize, Self)> = Vec::new();
        let mut step: usize = 128;
        let mut pow: Self = Self::pow10(step as u32);
        while step < approx_digits && pow <= *self {
            powers.push((step, pow.clone()));
            step *= 2;
            if step < approx_digits {
                pow = pow.mul(&pow);
            }
        }
        let mut out: String = String::with_capacity(approx_digits);
        self.write_digits_dc(&powers, None, &mut out);
        if out.is_empty() {
            out.push('0');
        }
        out
    }

    /// Formats a small integer to decimal digits by repeated division by `10^9`.
    fn to_digits_small(&self) -> String {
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

    /// Appends decimal digits by divide and conquer, padding with leading zeros when `pad` is set.
    fn write_digits_dc(&self, powers: &[(usize, Self)], pad: Option<usize>, out: &mut String) {
        if self.limbs.len() <= 32 {
            let text: String = self.to_digits_small();
            if let Some(width) = pad {
                for _ in text.len()..width {
                    out.push('0');
                }
            }
            out.push_str(text.as_str());
            return;
        }
        let split: Option<&(usize, Self)> = match pad {
            Some(width) => powers
                .iter()
                .rev()
                .find(|(step, _): &&(usize, Self)| *step < width),
            None => powers
                .iter()
                .rev()
                .find(|(_, pow): &&(usize, Self)| *pow <= *self),
        };
        let Some((step, pow)) = split else {
            let text: String = self.to_digits_small();
            if let Some(width) = pad {
                for _ in text.len()..width {
                    out.push('0');
                }
            }
            out.push_str(text.as_str());
            return;
        };
        let (hi, lo): (Self, Self) = self.div_rem_big(pow);
        let hi_pad: Option<usize> = pad.map(|width: usize| width - *step);
        hi.write_digits_dc(powers, hi_pad, out);
        lo.write_digits_dc(powers, Some(*step), out);
    }
}
