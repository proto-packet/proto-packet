/// Implements the source and the element of a generated enum, which is stored as its tag number.
///
/// # Note
/// - The enum implements [Enum](crate::types::Enum), which gives its tag number.
/// - The impls are in this macro, since a generic impl for every enum would conflict with others.
/// - The functions name the ref and the view through the trait, since a case can be named `Ref`.
#[doc(hidden)]
#[macro_export]
macro_rules! impl_enum_element {
    ($type:ty) => {
        unsafe impl $crate::io::Source for $type {
            type Native = Self;

            #[inline]
            fn source_len(&self) -> $crate::support::core::result::Result<usize, $crate::Error> {
                $crate::support::core::result::Result::Ok(2)
            }

            #[inline]
            unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
                unsafe { $crate::support::encode_enum_unchecked(*self, target, 0) };
                2
            }
        }

        unsafe impl $crate::io::Element for $type {
            type Ref<'a> = Self;

            type View<'a> = Self;

            const SIZE: $crate::support::core::option::Option<usize> =
                $crate::support::core::option::Option::Some(2);

            const LEVELS: $crate::support::core::option::Option<usize> =
                $crate::support::core::option::Option::Some(0);

            const IS_NEVER_ZERO: bool = true;

            #[inline]
            fn validate_element(
                bytes: &[u8],
            ) -> $crate::support::core::result::Result<(), $crate::Error> {
                $crate::support::check_exact_len(bytes, 2)?;
                $crate::support::check_enum(bytes, 0)
            }

            #[inline]
            unsafe fn read_element_unchecked(
                bytes: &[u8],
            ) -> <Self as $crate::io::Element>::Ref<'_> {
                unsafe { $crate::support::decode_enum_unchecked(bytes, 0) }
            }

            #[inline]
            fn decode_element(element: <Self as $crate::io::Element>::Ref<'_>) -> Self {
                element
            }

            #[inline]
            fn element_view(&self) -> <Self as $crate::io::Element>::View<'_> {
                *self
            }

            #[inline]
            fn ref_view(
                element: <Self as $crate::io::Element>::Ref<'_>,
            ) -> <Self as $crate::io::Element>::View<'_> {
                element
            }

            #[inline]
            fn eq_element(&self, element: <Self as $crate::io::Element>::Ref<'_>) -> bool {
                *self == element
            }

            #[inline]
            fn cmp_element(
                &self,
                element: <Self as $crate::io::Element>::Ref<'_>,
            ) -> $crate::support::core::cmp::Ordering {
                $crate::support::core::cmp::Ord::cmp(self, &element)
            }

            #[inline]
            fn cmp_refs(
                a: <Self as $crate::io::Element>::Ref<'_>,
                b: <Self as $crate::io::Element>::Ref<'_>,
            ) -> $crate::support::core::cmp::Ordering {
                $crate::support::core::cmp::Ord::cmp(&a, &b)
            }
        }
    };
}
