use crate::rust::{FieldKind, TypedField};
use crate::{FieldLayout, FieldPresence, TypeLevels};
use code_gen::rust::RustType;
use proto_packet_tree::TypeTag;

/// What the generator knows about a field of a struct.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct StructFieldContext {
    name: String,
    rust_name: String,
    ident: String,
    type_tag: TypeTag,
    kind: FieldKind,
    levels: TypeLevels,
    rust_type: RustType,
    builder_type: String,
    is_copy: bool,
    layout: FieldLayout,
    presence: FieldPresence,
    is_boxed: bool,
}

impl StructFieldContext {
    //! Construction

    /// Creates the [StructFieldContext].
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        name: String,
        rust_name: String,
        ident: String,
        type_tag: TypeTag,
        kind: FieldKind,
        levels: TypeLevels,
        rust_type: RustType,
        is_copy: bool,
        layout: FieldLayout,
        presence: FieldPresence,
    ) -> Self {
        Self {
            name,
            rust_name,
            ident,
            type_tag,
            kind,
            levels,
            rust_type,
            builder_type: String::default(),
            is_copy,
            layout,
            presence,
            is_boxed: false,
        }
    }

    /// Sets the type of the value of the field in a builder. Returns the context itself.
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

impl StructFieldContext {
    //! Properties

    /// Checks if the Rust type is `Copy`.
    pub(crate) fn is_copy(&self) -> bool {
        self.is_copy
    }

    /// Gets the layout.
    pub(crate) fn layout(&self) -> FieldLayout {
        self.layout
    }

    /// Gets how the field tells that it is present.
    pub(crate) fn presence(&self) -> FieldPresence {
        self.presence
    }
}

impl TypedField for StructFieldContext {
    fn name(&self) -> &str {
        self.name.as_str()
    }

    fn rust_name(&self) -> &str {
        self.rust_name.as_str()
    }

    fn ident(&self) -> &str {
        self.ident.as_str()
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
        self.presence.is_optional()
    }

    fn is_boxed(&self) -> bool {
        self.is_boxed
    }
}
