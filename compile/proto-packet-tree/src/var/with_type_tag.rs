use crate::TypeTag;

/// An element with a type tag.
pub trait WithTypeTag {
    /// Gets the type tag.
    fn type_tag(&self) -> &TypeTag;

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GeneralType, StructField, field_name};

    #[test]
    fn works_as_a_trait_object() {
        let type_tag: TypeTag = TypeTag::from(GeneralType::Boolean);
        let mut field: StructField = StructField::new(field_name("value"), type_tag.clone());
        let element: &mut dyn WithTypeTag = &mut field;
        element.set_boxed(true);
        assert!(element.is_boxed());
        assert_eq!(element.type_tag(), &type_tag);
    }
}
