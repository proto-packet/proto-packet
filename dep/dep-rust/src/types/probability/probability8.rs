use crate::types::probability::impl_probability::impl_probability;

/// A probability, which is an unsigned 8-bit integer `n` of `n / u8::MAX`.
///
/// # Note
/// - So 0 and 1 are exact, and every `u8` is a probability.
/// - It is ordered by its bits, which is the order of its probability.
#[must_use]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Default)]
#[repr(transparent)]
pub struct Probability8 {
    bits: u8,
}

impl_probability!(Probability8, u8);
