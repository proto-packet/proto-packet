use crate::support::cmp_le_bytes;
use crate::variant::VariantRef;
use core::cmp::Ordering;
use core::num::NonZeroU16;

/// Compares the tag numbers `a` and `b` of two variants by their encoded bytes.
#[inline]
#[must_use]
pub fn cmp_tags(a: NonZeroU16, b: NonZeroU16) -> Ordering {
    cmp_le_bytes(u64::from(a.get()), u64::from(b.get()), VariantRef::TAG_SIZE)
}
