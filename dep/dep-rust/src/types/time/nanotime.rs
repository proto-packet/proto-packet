use crate::types::time::impl_time::impl_time;

/// A point in time.
///
/// The number of nanoseconds since the epoch: `1970-01-01 00:00:00 UTC`.
///
/// # Note
/// - Leap seconds aren't counted.
#[must_use]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug, Default)]
#[repr(transparent)]
pub struct Nanotime {
    value: i64,
}

impl_time!(Nanotime, i64);
