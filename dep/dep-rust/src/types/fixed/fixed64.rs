use crate::types::fixed::impl_fixed::impl_fixed;

/// A decimal of `P` digits, `S` of them after the point, kept as an `i64` times `10^S`.
///
/// # Note
/// - It is the type of a `fixed<P, S>` of at most 18 digits.
/// - So `P` is from 1 to 18, and `S` is from 0 to `P`.
/// - The scaled integer has at most `P` digits, so it is from `-(10^P - 1)` to `10^P - 1`.
/// - It is ordered by number.
#[must_use]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash)]
#[repr(transparent)]
pub struct Fixed64<const P: u32, const S: u32> {
    scaled: i64,
}

impl_fixed!(Fixed64, i64, 1, 18);
