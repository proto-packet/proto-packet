use crate::types::time::impl_time::impl_time;

/// A calendar date.
///
/// The number of days since the epoch, `1970-01-01`.
///
/// # Note
/// - A date has no time zone.
/// - A date is in the proleptic Gregorian calendar.
#[must_use]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug, Default)]
#[repr(transparent)]
pub struct Date {
    value: i32,
}

impl_time!(Date, i32);
