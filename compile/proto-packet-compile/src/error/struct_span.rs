use crate::CompileError;
use lex::lexer::Span;
use proto_packet_parse::{SchemaFileTree, TypeDecTree};
use proto_packet_tree::{FieldName, TypeName};

impl CompileError {
    //! Struct Spans
    //!
    //! # Note
    //! - The linked tree has no spans, so the span of a struct error is found in its parsed source.

    /// Finds the span of the name of the struct with the `type_name` in the `source`.
    pub(crate) fn struct_span(&self, source: &str, type_name: &TypeName) -> Option<Span> {
        let tree: SchemaFileTree = SchemaFileTree::parse_source(source).ok()?;
        Some(
            tree.type_dec_with_name(source, type_name.value())?
                .type_name(),
        )
    }

    /// Finds the span of the name of the field with the `field_name` of the struct with the `type_name`.
    pub(crate) fn field_span(
        &self,
        source: &str,
        type_name: &TypeName,
        field_name: &FieldName,
    ) -> Option<Span> {
        self.member_span(source, type_name, field_name.value())
    }

    /// Finds the span of the `member_name` of the type with the `type_name`.
    pub(crate) fn member_span(
        &self,
        source: &str,
        type_name: &TypeName,
        member_name: &str,
    ) -> Option<Span> {
        let tree: SchemaFileTree = SchemaFileTree::parse_source(source).ok()?;
        let type_dec: &TypeDecTree = tree.type_dec_with_name(source, type_name.value())?;
        Some(
            type_dec
                .member_with_name(source, member_name)?
                .member_name(),
        )
    }
}
