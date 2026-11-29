use crate::{FieldName, FieldNameRef, Options, TypeTag, WithFieldName};

/// A field of a struct.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct StructField {
    pub(crate) comments: Vec<String>,
    pub(crate) options: Options,
    field_name: FieldName,
    pub(crate) type_tag: TypeTag,
    pub(crate) is_boxed: bool,
}

impl StructField {
    //! Construction

    /// Creates a new [StructField].
    pub fn new(field_name: FieldName, type_tag: TypeTag) -> Self {
        Self {
            comments: Vec::default(),
            options: Options::default(),
            field_name,
            type_tag,
            is_boxed: false,
        }
    }
}

impl WithFieldName for StructField {
    fn field_name(&self) -> FieldNameRef<'_> {
        self.field_name.to_ref()
    }
}
