use crate::TypeLevels;
use crate::rust::{FieldKind, MemberContext};
use code_gen::rust::RustType;
use proto_packet_tree::TypeTag;

/// A field of a struct or a message, or a case of a variant, as the generated code holds it.
pub(crate) trait TypedField {
    /// Gets what the generator knows about every field and case.
    fn member(&self) -> &MemberContext;

    /// Gets the word for the kind of the field in a comment. (ex: `field`)
    fn noun(&self) -> &'static str {
        "field"
    }

    /// Gets the name of the field in the schema.
    fn name(&self) -> &str {
        self.member().name()
    }

    /// Gets the name of the field in Rust, from its `rust.name` config or its name.
    fn rust_name(&self) -> &str {
        self.member().rust_name()
    }

    /// Gets the Rust identifier the generated code gets the field by.
    fn ident(&self) -> &str {
        self.member().ident()
    }

    /// Gets the type tag.
    fn type_tag(&self) -> &TypeTag {
        self.member().type_tag()
    }

    /// Gets the kind of the type.
    fn kind(&self) -> &FieldKind {
        self.member().kind()
    }

    /// Gets the levels of the values of the type.
    fn levels(&self) -> TypeLevels {
        self.member().levels()
    }

    /// Gets the Rust type, in an `Option` if the field is optional.
    fn rust_type(&self) -> &RustType {
        self.member().rust_type()
    }

    /// Gets the Rust type of the value.
    fn value_type(&self) -> &str {
        self.member().value_type()
    }

    /// Gets the Rust type of the value of the field in a builder, as borrowed data.
    fn builder_type(&self) -> &str {
        self.member().builder_type()
    }

    /// Checks if the field is a list, an array, a set or a map, which has element setters.
    fn is_collection(&self) -> bool {
        matches!(
            self.kind(),
            FieldKind::List { .. }
                | FieldKind::Array { .. }
                | FieldKind::Set { .. }
                | FieldKind::Map { .. }
        )
    }

    /// Checks if the type of the value in a builder is a borrow. (ex: `&'a str`)
    fn is_builder_borrow(&self) -> bool {
        self.builder_type().starts_with('&')
    }

    /// Checks if the field is optional.
    fn is_optional(&self) -> bool {
        self.member().is_optional()
    }

    /// Checks if the native type holds the value in a `Box`.
    fn is_boxed(&self) -> bool {
        self.member().is_boxed()
    }

    /// Checks if the field is deprecated.
    fn is_deprecated(&self) -> bool {
        self.member().is_deprecated()
    }
}
