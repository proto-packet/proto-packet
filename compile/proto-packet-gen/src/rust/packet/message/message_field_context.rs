use crate::rust::{MemberContext, TypedField};

/// What the generator knows about a field of a message.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct MessageFieldContext {
    member: MemberContext,
    tag_number: u16,
    high_index: usize,
}

impl MessageFieldContext {
    //! Construction

    /// Creates a new [MessageFieldContext].
    pub(crate) const fn new(member: MemberContext, tag_number: u16, high_index: usize) -> Self {
        Self {
            member,
            tag_number,
            high_index,
        }
    }
}

impl MessageFieldContext {
    //! Tags

    /// The largest tag number that is a bit of an encoded message.
    const BIT_TAGS: u16 = 64;

    /// Checks if the `tag_number` is a high tag, which is stored in the list of high tags.
    pub(crate) const fn is_high_tag(tag_number: u16) -> bool {
        tag_number > Self::BIT_TAGS
    }
}

impl MessageFieldContext {
    //! Properties

    /// Gets the tag number.
    pub(crate) fn tag_number(&self) -> u16 {
        self.tag_number
    }

    /// Checks if the tag number is a high tag.
    pub(crate) fn is_high(&self) -> bool {
        Self::is_high_tag(self.tag_number)
    }

    /// Gets the number of high tags of the message that are less than the tag number.
    ///
    /// # Note
    /// - The index is where a high tag is stored in a message that has all its high tags.
    pub(crate) fn high_index(&self) -> usize {
        self.high_index
    }
}

impl TypedField for MessageFieldContext {
    fn member(&self) -> &MemberContext {
        &self.member
    }
}
