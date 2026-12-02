use crate::{
    Config, FieldName, FieldNameRef, TaggedMember, TreeError, TypeName, TypeTag, WithFieldName,
};
use std::num::NonZeroU16;

/// A field of a message.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct MessageField {
    pub(crate) comments: Vec<String>,
    pub(crate) config: Config,
    pub(crate) is_deprecated: bool,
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
            config: Config::default(),
            is_deprecated: false,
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

impl TaggedMember for MessageField {
    fn member_name(&self) -> &str {
        self.field_name.value()
    }

    fn member_tag_number(&self) -> NonZeroU16 {
        self.tag_number
    }

    fn duplicate_name_error(&self, type_name: TypeName) -> TreeError {
        TreeError::DuplicateFieldName {
            type_name,
            field_name: self.field_name.clone(),
        }
    }
}
