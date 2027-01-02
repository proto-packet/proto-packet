/// Declares an enum of types from one list of variants and names.
///
/// The doc comment of a variant is also the description of its type.
macro_rules! impl_type {
    (
        $(#[$type_meta:meta])*
        $type:ident {
            $($(#[doc = $doc:literal])+ $variant:ident: $name:literal,)*
        }
    ) => {
        $(#[$type_meta])*
        #[must_use]
        #[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug)]
        pub enum $type {
            $($(#[doc = $doc])+ $variant,)*
        }

        impl $type {
            //! Constants

            /// The types.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)*];
        }

        impl $type {
            //! Construction

            /// Gets the type from the `name`.
            #[must_use]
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
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name,)*
                }
            }

            /// Gets the description. (ex: `An unsigned 8-bit integer.`)
            #[must_use]
            pub fn description(self) -> &'static str {
                match self {
                    $(Self::$variant => concat!($($doc),+).trim_start(),)*
                }
            }
        }

        impl ::std::fmt::Display for $type {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str(self.name())
            }
        }
    };
}
pub(crate) use impl_type;
