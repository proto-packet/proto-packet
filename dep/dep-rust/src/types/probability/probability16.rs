use crate::types::probability::impl_probability::impl_probability;

/// A probability, which is an unsigned 16-bit integer `n` of `n / u16::MAX`.
///
/// # Note
/// - So 0 and 1 are exact, and every `u16` is a probability.
/// - It is ordered by its bits, which is the order of its probability.
#[must_use]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Default)]
#[repr(transparent)]
pub struct Probability16 {
    bits: u16,
}

impl_probability!(Probability16, u16);
