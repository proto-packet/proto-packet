use crate::var::impl_type::impl_type;

impl_type! {
    /// A time type.
    TimeType {
        /// A point in time, in nanoseconds since the epoch. (i64)
        Nanotime: "nanotime",

        /// A point in time, in microseconds since the epoch. (i64)
        Microtime: "microtime",

        /// A point in time, in milliseconds since the epoch. (i64)
        Millitime: "millitime",

        /// A calendar date, in days since the epoch. (i32)
        Date: "date",

        /// A span of time, in nanoseconds. (i64)
        Duration: "duration",

        /// A time of day, in nanoseconds since midnight, which is less than a day. (u64)
        TimeOfDay: "timeofday",
    }
}
