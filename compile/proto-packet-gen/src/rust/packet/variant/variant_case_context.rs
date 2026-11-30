use crate::TypeLevels;
use crate::rust::{FieldKind, TypedField};
use code_gen::rust::RustType;
use proto_packet_tree::TypeTag;

/// What the generator knows about a case of a variant.
///
/// # Note
/// - A case is gotten like an optional field, since a variant holds it or it doesn't.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct VariantCaseContext {
    name: String,
    rust_name: String,
    case_ident: String,
    getter_ident: String,
    type_tag: TypeTag,
    kind: FieldKind,
    levels: TypeLevels,
    rust_type: RustType,
    builder_type: String,
    value_type: String,
    tag_number: u16,
    is_boxed: bool,
}

impl VariantCaseContext {
    //! Construction

    /// Creates the [VariantCaseContext].
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        name: String,
        rust_name: String,
        case_ident: String,
        getter_ident: String,
        type_tag: TypeTag,
        kind: FieldKind,
        levels: TypeLevels,
        rust_type: RustType,
        value_type: String,
        tag_number: u16,
    ) -> Self {
        Self {
            name,
            rust_name,
            case_ident,
            getter_ident,
            type_tag,
            kind,
            levels,
            rust_type,
            builder_type: String::default(),
            value_type,
            tag_number,
            is_boxed: false,
        }
    }

    /// Sets the type of the value of the case in a builder. Returns the context itself.
    pub(crate) fn with_builder_type(mut self, builder_type: String) -> Self {
        self.builder_type = builder_type;
        self
    }

    /// Sets if the native type holds the value in a `Box`. Returns the context itself.
    pub(crate) fn with_boxed(mut self, is_boxed: bool) -> Self {
        self.is_boxed = is_boxed;
        self
    }
}

impl VariantCaseContext {
    //! Properties

    /// Gets the Rust identifier of the case of the native enum.
    pub(crate) fn case_ident(&self) -> &str {
        self.case_ident.as_str()
    }

    /// Gets the Rust type of the value, which the getter of the case returns in an `Option`.
    pub(crate) fn value_type(&self) -> &str {
        self.value_type.as_str()
    }

    /// Gets the tag number.
    pub(crate) fn tag_number(&self) -> u16 {
        self.tag_number
    }
}

impl TypedField for VariantCaseContext {
    fn noun(&self) -> &'static str {
        "case"
    }

    fn name(&self) -> &str {
        self.name.as_str()
    }

    fn rust_name(&self) -> &str {
        self.rust_name.as_str()
    }

    fn ident(&self) -> &str {
        self.getter_ident.as_str()
    }

    fn type_tag(&self) -> &TypeTag {
        &self.type_tag
    }

    fn kind(&self) -> &FieldKind {
        &self.kind
    }

    fn levels(&self) -> TypeLevels {
        self.levels
    }

    fn rust_type(&self) -> &RustType {
        &self.rust_type
    }

    fn builder_type(&self) -> &str {
        self.builder_type.as_str()
    }

    fn is_optional(&self) -> bool {
        true
    }

    fn is_boxed(&self) -> bool {
        self.is_boxed
    }
}
