/// Declares an enum of types from one list of variants & names.
macro_rules! impl_type {
    (
        $(#[$type_meta:meta])*
        $type:ident {
            $($(#[$meta:meta])* $variant:ident: $name:literal,)*
        }
    ) => {
        $(#[$type_meta])*
        #[must_use]
        #[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
        pub enum $type {
            $($(#[$meta])* $variant,)*
        }

        impl $type {
            //! Constants

            /// The types.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)*];
        }

        impl $type {
            //! Construction

            /// Gets the type from the `name`.
            pub fn from_name(name: &str) -> Option<Self> {
                match name {
                    $($name => Some(Self::$variant),)*
                    _ => None,
                }
            }
        }

        impl $type {
            //! Properties

            /// Gets the name.
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name,)*
                }
            }
        }
    };
}
pub(crate) use impl_type;
