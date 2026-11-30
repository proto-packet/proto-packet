use crate::types::time::impl_time::impl_time;

/// A duration of time in nanoseconds.
#[must_use]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug, Default)]
#[repr(transparent)]
pub struct Duration {
    value: i64,
}

impl_time!(Duration, i64);
