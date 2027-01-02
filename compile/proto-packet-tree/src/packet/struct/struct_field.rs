use crate::{Config, FieldName, FieldNameRef, TypeTag, WithFieldName};

/// A field of a struct.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct StructField {
    pub(crate) comments: Vec<String>,
    pub(crate) config: Config,
    pub(crate) is_deprecated: bool,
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
            config: Config::default(),
            is_deprecated: false,
            field_name,
            type_tag,
            is_boxed: false,
        }
    }
}

impl StructField {
    //! Optional

    /// Checks if the field is optional.
    ///
    /// # Note
    /// - Only the outer `option` makes the field optional. (ex: `option<option<u8>>`)
    #[must_use]
    pub const fn is_optional(&self) -> bool {
        matches!(self.type_tag, TypeTag::Option { .. })
    }

    /// Gets the type tag of the field without its outer `option`.
    pub fn base_type_tag(&self) -> &TypeTag {
        match &self.type_tag {
            TypeTag::Option { base } => base,
            type_tag => type_tag,
        }
    }
}

impl WithFieldName for StructField {
    fn field_name(&self) -> FieldNameRef<'_> {
        self.field_name.to_ref()
    }
}
