use crate::TypeTag;

/// An element with a type tag.
pub trait WithTypeTag {
    /// Gets the type tag.
    fn type_tag(&self) -> &TypeTag;

    /// Sets the `type_tag`.
    fn set_type_tag(&mut self, type_tag: TypeTag);

    /// Sets the `type_tag`. Returns the element itself.
    #[must_use]
    fn with_type_tag(mut self, type_tag: TypeTag) -> Self
    where
        Self: Sized,
    {
        self.set_type_tag(type_tag);
        self
    }

    /// Checks if the element is boxed.
    fn is_boxed(&self) -> bool;

    /// Sets if the element `is_boxed`.
    fn set_boxed(&mut self, is_boxed: bool);

    /// Sets if the element `is_boxed`. Returns the element itself.
    #[must_use]
    fn with_boxed(mut self, is_boxed: bool) -> Self
    where
        Self: Sized,
    {
        self.set_boxed(is_boxed);
        self
    }
}

/// Implements [WithTypeTag] for a type with `type_tag: TypeTag` and `is_boxed: bool` fields.
macro_rules! impl_with_type_tag {
    ($type:ty) => {
        impl $crate::WithTypeTag for $type {
            fn type_tag(&self) -> &$crate::TypeTag {
                &self.type_tag
            }

            fn set_type_tag(&mut self, type_tag: $crate::TypeTag) {
                self.type_tag = type_tag;
            }

            fn is_boxed(&self) -> bool {
                self.is_boxed
            }

            fn set_boxed(&mut self, is_boxed: bool) {
                self.is_boxed = is_boxed;
            }
        }
    };
}
pub(crate) use impl_with_type_tag;
