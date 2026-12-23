/// A time of day, in nanoseconds since midnight.
///
/// # Note
/// - A time of day has no date and no time zone.
/// - It is less than a day, so the last one is `23:59:59.999999999`.
/// - A leap second has no time of day.
#[must_use]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug, Default)]
#[repr(transparent)]
pub struct TimeOfDay {
    value: u64,
}

impl TimeOfDay {
    //! Constants

    /// The number of nanoseconds in a second.
    const SECOND: u64 = 1_000_000_000;

    /// The number of nanoseconds in a day, which every time of day is less than.
    pub const DAY: u64 = 24 * 60 * 60 * Self::SECOND;
}

impl TimeOfDay {
    //! Construction

    /// Creates a new time of day with the nanoseconds since midnight, if it is less than a day.
    pub const fn new(value: u64) -> Option<Self> {
        if value < Self::DAY {
            Some(Self { value })
        } else {
            None
        }
    }

    /// Creates a new time of day with the nanoseconds since midnight, without checking them.
    ///
    /// # Safety
    /// The `value` must be less than a day.
    pub const unsafe fn new_unchecked(value: u64) -> Self {
        debug_assert!(value < Self::DAY);

        Self { value }
    }

    /// Creates a new time of day from its parts, if each is in its range.
    ///
    /// # Note
    /// - The `hour` is less than 24, the `minute` and the `second` less than 60.
    /// - The `nanosecond` is less than a second.
    pub const fn from_parts(hour: u8, minute: u8, second: u8, nanosecond: u32) -> Option<Self> {
        if hour >= 24 || minute >= 60 || second >= 60 || nanosecond as u64 >= Self::SECOND {
            return None;
        }
        let seconds: u64 = (hour as u64 * 60 + minute as u64) * 60 + second as u64;
        Some(Self {
            value: seconds * Self::SECOND + nanosecond as u64,
        })
    }
}

impl TryFrom<u64> for TimeOfDay {
    type Error = crate::Error;

    fn try_from(value: u64) -> Result<Self, Self::Error> {
        Self::new(value).ok_or(crate::Error::InvalidTimeOfDay)
    }
}

impl From<TimeOfDay> for u64 {
    fn from(value: TimeOfDay) -> Self {
        value.value
    }
}

impl TimeOfDay {
    //! Properties

    /// Gets the nanoseconds since midnight.
    #[must_use]
    pub const fn value(self) -> u64 {
        self.value
    }

    /// Gets the hour, from 0 to 23.
    #[must_use]
    pub const fn hour(self) -> u8 {
        (self.value / (60 * 60 * Self::SECOND)) as u8
    }

    /// Gets the minute of the hour, from 0 to 59.
    #[must_use]
    pub const fn minute(self) -> u8 {
        (self.value / (60 * Self::SECOND) % 60) as u8
    }

    /// Gets the second of the minute, from 0 to 59.
    #[must_use]
    pub const fn second(self) -> u8 {
        (self.value / Self::SECOND % 60) as u8
    }

    /// Gets the nanosecond of the second.
    #[must_use]
    pub const fn nanosecond(self) -> u32 {
        (self.value % Self::SECOND) as u32
    }
}
