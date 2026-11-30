use crate::TypeLevels;
use crate::rust::FieldKind;
use code_gen::rust::RustType;
use proto_packet_tree::TypeTag;

/// A field of a struct or a message, or a case of a variant, as the generated code holds it.
pub(crate) trait TypedField {
    /// Gets the word for the kind of the field in a comment. (ex: `field`)
    fn noun(&self) -> &'static str {
        "field"
    }

    /// Gets the name of the field in the schema.
    fn name(&self) -> &str;

    /// Gets the name of the field in Rust, which is its `rust.name` option or its name.
    fn rust_name(&self) -> &str;

    /// Gets the Rust identifier the generated code gets the field by.
    fn ident(&self) -> &str;

    /// Gets the type tag.
    fn type_tag(&self) -> &TypeTag;

    /// Gets the kind of the type.
    fn kind(&self) -> &FieldKind;

    /// Gets the levels of the values of the type.
    fn levels(&self) -> TypeLevels;

    /// Gets the Rust type, which is an `Option` if the field is optional.
    fn rust_type(&self) -> &RustType;

    /// Gets the Rust type of the value of the field in a builder, which borrows its data.
    fn builder_type(&self) -> &str;

    /// Checks if the field is optional.
    fn is_optional(&self) -> bool;

    /// Checks if the native type holds the value in a `Box`.
    fn is_boxed(&self) -> bool;
}
