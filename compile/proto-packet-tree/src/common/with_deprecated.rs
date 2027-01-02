/// An element that can be deprecated. (ex: a type declaration or a field)
pub trait WithDeprecated {
    /// Checks if the element is deprecated.
    fn is_deprecated(&self) -> bool;

    /// Sets if the element `is_deprecated`.
    fn set_deprecated(&mut self, is_deprecated: bool);

    /// Sets if the element `is_deprecated`. Returns the element itself.
    #[must_use]
    fn with_deprecated(mut self, is_deprecated: bool) -> Self
    where
        Self: Sized,
    {
        self.set_deprecated(is_deprecated);
        self
    }
}

/// Implements [WithDeprecated] for a type with an `is_deprecated: bool` field.
macro_rules! impl_with_deprecated {
    ($type:ty) => {
        impl $crate::WithDeprecated for $type {
            fn is_deprecated(&self) -> bool {
                self.is_deprecated
            }

            fn set_deprecated(&mut self, is_deprecated: bool) {
                self.is_deprecated = is_deprecated;
            }
        }
    };
}
pub(crate) use impl_with_deprecated;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Message, type_name};

    #[test]
    fn works_as_a_trait_object() {
        let mut message: Message = Message::new(type_name("Note"));
        let element: &mut dyn WithDeprecated = &mut message;
        element.set_deprecated(true);
        assert!(element.is_deprecated());
    }
}
