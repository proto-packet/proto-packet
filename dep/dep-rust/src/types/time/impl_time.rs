/// Implements a time type that is a whole integer.
///
/// The type holds the `$int` in a `value` field.
macro_rules! impl_time {
    ($name:ident, $int:ty) => {
        impl $name {
            //! Construction

            /// Creates a new time with the `value`.
            pub const fn new(value: $int) -> Self {
                Self { value }
            }
        }

        impl From<$int> for $name {
            fn from(value: $int) -> Self {
                Self::new(value)
            }
        }

        impl From<$name> for $int {
            fn from(value: $name) -> Self {
                value.value
            }
        }

        impl $name {
            //! Properties

            /// Gets the value.
            #[must_use]
            pub const fn value(self) -> $int {
                self.value
            }
        }
    };
}

pub(crate) use impl_time;
