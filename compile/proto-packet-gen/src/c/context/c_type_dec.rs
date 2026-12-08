use proto_packet_tree::{ModPath, QualifiedName, TypeDec, WithTypeName};

/// A type declaration of a project, with its names.
#[must_use]
#[derive(Copy, Clone, Debug)]
pub(crate) struct CTypeDec<'a> {
    /// The mod path of the schema file.
    pub(crate) mod_path: &'a ModPath,

    /// The type declaration.
    pub(crate) type_dec: &'a TypeDec,
}

impl CTypeDec<'_> {
    //! Properties

    /// Gets the name in the schema, with the mod path. (ex: `structs.fields.Point`)
    pub(crate) fn schema_name(&self) -> String {
        self.qualified_name().value().to_string()
    }

    /// Gets the qualified name.
    pub(crate) fn qualified_name(&self) -> QualifiedName {
        QualifiedName::from_parts(self.mod_path.to_ref(), self.type_dec.type_name())
    }
}
