use proto_packet_tree::{FieldNameRef, TypeTag};

/// A field of a struct or a message, with its names in the language.
#[derive(Clone, Debug)]
pub(crate) struct JvmField<'a> {
    /// The name in the schema, which JSON uses.
    pub(crate) schema_name: FieldNameRef<'a>,

    /// The name of the member, which is a getter or a property.
    pub(crate) name: String,

    /// The name with its first letter uppercase, for the names of its other functions.
    pub(crate) upper: String,

    /// The type of a value, which is the base type of an optional struct field.
    pub(crate) type_tag: &'a TypeTag,

    /// Whether the field can be absent, like an optional struct field or a message field.
    pub(crate) is_optional: bool,

    /// The tag number of a message field.
    pub(crate) tag_number: Option<u16>,
}
