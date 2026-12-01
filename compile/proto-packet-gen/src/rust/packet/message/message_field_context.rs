use crate::rust::{MemberContext, TypedField};

/// What the generator knows about a field of a message.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct MessageFieldContext {
    member: MemberContext,
    tag_number: u16,
    tag_index: usize,
}

impl MessageFieldContext {
    //! Construction

    /// Creates a new [MessageFieldContext].
    pub(crate) const fn new(member: MemberContext, tag_number: u16, tag_index: usize) -> Self {
        Self {
            member,
            tag_number,
            tag_index,
        }
    }
}

impl MessageFieldContext {
    //! Properties

    /// Gets the tag number.
    pub(crate) fn tag_number(&self) -> u16 {
        self.tag_number
    }

    /// Gets the index of the field among the fields of the message, by tag number.
    ///
    /// # Note
    /// - The index is where the field is stored in a message that has all its fields.
    pub(crate) fn tag_index(&self) -> usize {
        self.tag_index
    }
}

impl TypedField for MessageFieldContext {
    fn member(&self) -> &MemberContext {
        &self.member
    }
}
