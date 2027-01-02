/// Declares an enum of types from one list of variants and names.
///
/// The first doc comment line of a variant is also the description of its type.
macro_rules! impl_type {
    (
        $(#[$type_meta:meta])*
        $type:ident {
            $(
                #[doc = $doc:literal]
                $(#[doc = $extra_doc:literal])*
                $variant:ident: $name:literal,
            )*
        }
    ) => {
        $(#[$type_meta])*
        #[must_use]
        #[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
        pub enum $type {
            $(
                #[doc = $doc]
                $(#[doc = $extra_doc])*
                $variant,
            )*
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
                    $(Self::$variant => $doc.trim(),)*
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

#[cfg(test)]
#[expect(unreachable_pub, reason = "the macro declares a public type")]
mod tests {
    impl_type! {
        /// A test type enum.
        SampleType {
            /// First summary line.
            ///
            /// Extra details that should not appear in description.
            MultiLine: "multi",
        }
    }

    #[test]
    fn description_uses_first_doc_line() {
        assert_eq!(SampleType::ALL, &[SampleType::MultiLine]);
        assert_eq!(SampleType::from_name("multi"), Some(SampleType::MultiLine));
        assert_eq!(SampleType::MultiLine.name(), "multi");
        assert_eq!(SampleType::MultiLine.to_string(), "multi");
        assert_eq!(SampleType::MultiLine.description(), "First summary line.");
    }
}
