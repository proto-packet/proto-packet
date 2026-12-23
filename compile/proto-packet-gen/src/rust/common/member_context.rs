use crate::TypeLevels;
use crate::rust::{FieldKind, ProjectContext, RustGenerator};
use code_gen::rust::RustType;
use proto_packet_tree::{TypeTag, WithConfig, WithDeprecated};

/// What the generator knows about a field or a case, whatever its type declaration.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct MemberContext {
    name: String,
    rust_name: String,
    ident: String,
    type_tag: TypeTag,
    kind: FieldKind,
    levels: TypeLevels,
    rust_type: RustType,
    value_type: String,
    builder_type: String,
    is_optional: bool,
    is_boxed: bool,
    is_deprecated: bool,
}

impl RustGenerator {
    //! Member Contexts

    /// Creates the context of the `member` with the `name` and the `type_tag`.
    ///
    /// # Note
    /// - The `member` has the config of the field or the case, and if it is deprecated.
    /// - The member `is_boxed` in the schema, and its Rust type is an `Option` if it `is_optional`.
    /// - An enum is never held in a box.
    pub(crate) fn member_context<M>(
        &self,
        project_context: &ProjectContext,
        member: &M,
        name: &str,
        type_tag: &TypeTag,
        is_boxed: bool,
        is_optional: bool,
    ) -> MemberContext
    where
        M: WithConfig + WithDeprecated,
    {
        let rust_name: &str = Self::LANGUAGE.element_name(member, name);
        let rust_type: RustType = self.rust_type(project_context, type_tag);
        let is_boxed: bool = self.is_field_boxed(project_context, is_boxed, type_tag);
        MemberContext {
            name: name.to_string(),
            rust_name: rust_name.to_string(),
            ident: self.ident(rust_name),
            type_tag: type_tag.clone(),
            kind: self.field_kind(project_context, type_tag),
            levels: project_context.levels().type_levels(type_tag),
            value_type: rust_type.to_string(),
            rust_type: if is_optional {
                rust_type.to_option()
            } else {
                rust_type
            },
            builder_type: self.builder_type(project_context, type_tag, is_boxed),
            is_optional,
            is_boxed,
            is_deprecated: member.is_deprecated(),
        }
    }
}

impl MemberContext {
    //! Properties

    /// Gets the name in the schema.
    pub(crate) fn name(&self) -> &str {
        self.name.as_str()
    }

    /// Gets the name in Rust, from its `rust.name` config or its name.
    pub(crate) fn rust_name(&self) -> &str {
        self.rust_name.as_str()
    }

    /// Gets the Rust identifier of the name in Rust.
    pub(crate) fn ident(&self) -> &str {
        self.ident.as_str()
    }

    /// Gets the type tag.
    pub(crate) fn type_tag(&self) -> &TypeTag {
        &self.type_tag
    }

    /// Gets the kind of the type.
    pub(crate) fn kind(&self) -> &FieldKind {
        &self.kind
    }

    /// Gets the levels of the values of the type.
    pub(crate) fn levels(&self) -> TypeLevels {
        self.levels
    }

    /// Gets the Rust type, in an `Option` if the member is optional.
    pub(crate) fn rust_type(&self) -> &RustType {
        &self.rust_type
    }

    /// Gets the Rust type of the value.
    pub(crate) fn value_type(&self) -> &str {
        self.value_type.as_str()
    }

    /// Gets the Rust type of the value in a builder, as borrowed data.
    pub(crate) fn builder_type(&self) -> &str {
        self.builder_type.as_str()
    }

    /// Checks if the member is optional.
    pub(crate) fn is_optional(&self) -> bool {
        self.is_optional
    }

    /// Checks if the native type holds the value in a `Box`.
    pub(crate) fn is_boxed(&self) -> bool {
        self.is_boxed
    }

    /// Checks if the field or the case is deprecated.
    pub(crate) const fn is_deprecated(&self) -> bool {
        self.is_deprecated
    }
}
