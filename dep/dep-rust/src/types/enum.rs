use std::num::NonZeroU16;

/// A generated enum, which is stored as the tag number of its case.
///
/// # Note
/// - A tag number is from 1 to 65,535, so 0 is never a case.
/// - Every tag number is a case, since an enum keeps a tag number it doesn't have a case for.
/// - The order of an enum is the order of its tag numbers.
///
/// # Safety
/// The tag number of a case must never be 0.
///
/// # Note
/// - A reader trusts a written enum to be a tag number.
pub unsafe trait Enum: Copy + Ord + 'static {
    /// Gets the case with the `tag_number`.
    fn from_tag_number(tag_number: NonZeroU16) -> Self;

    /// Gets the tag number of the case.
    fn tag_number(self) -> NonZeroU16;
}
