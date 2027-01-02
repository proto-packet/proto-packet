use crate::{Reserved, TreeError};

/// An element with reserved tag numbers and names.
pub trait WithReserved {
    /// Gets the tag numbers and the names that the members can't use.
    fn reserved(&self) -> &Reserved;

    /// Sets the `reserved` tag numbers and names.
    fn set_reserved(&mut self, reserved: Reserved) -> Result<(), TreeError>;
}

/// Implements [WithReserved] for a type with `type_name`, `reserved` and `$members` fields.
macro_rules! impl_with_reserved {
    ($type:ty, $members:ident) => {
        impl $crate::WithReserved for $type {
            fn reserved(&self) -> &$crate::Reserved {
                &self.reserved
            }

            fn set_reserved(
                &mut self,
                reserved: $crate::Reserved,
            ) -> Result<(), $crate::TreeError> {
                for member in &self.$members {
                    reserved.allows_member(
                        &self.type_name,
                        $crate::TaggedMember::member_tag_number(member),
                        $crate::TaggedMember::member_name(member),
                    )?;
                }
                self.reserved = reserved;
                Ok(())
            }
        }
    };
}
pub(crate) use impl_with_reserved;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Message, type_name};

    #[test]
    fn works_as_a_trait_object() {
        let message: Message = Message::new(type_name("Note"));
        let element: &dyn WithReserved = &message;
        assert_eq!(element.reserved(), &Reserved::default());
    }
}
