use crate::{FieldName, FieldNameRef, Options, TypeTag, WithFieldName};
use std::num::NonZeroU16;

/// A field of a message.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct MessageField {
    pub(crate) comments: Vec<String>,
    pub(crate) options: Options,
    field_name: FieldName,
    pub(crate) type_tag: TypeTag,
    pub(crate) is_boxed: bool,
    tag_number: NonZeroU16,
}

impl MessageField {
    //! Construction

    /// Creates a new [MessageField].
    pub fn new(field_name: FieldName, type_tag: TypeTag, tag_number: NonZeroU16) -> Self {
        Self {
            comments: Vec::default(),
            options: Options::default(),
            field_name,
            type_tag,
            is_boxed: false,
            tag_number,
        }
    }
}

impl MessageField {
    //! Tag Number

    /// Gets the tag number.
    #[must_use]
    pub const fn tag_number(&self) -> NonZeroU16 {
        self.tag_number
    }
}

impl WithFieldName for MessageField {
    fn field_name(&self) -> FieldNameRef<'_> {
        self.field_name.to_ref()
    }
}
