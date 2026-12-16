use crate::CompileError;
use lex::lexer::Span;
use proto_packet_gen::GenError;
use proto_packet_parse::{ConfigTree, SchemaFileTree, TypeDecTree};
use proto_packet_tree::{ConfigName, TypeName};

impl CompileError {
    //! Gen Spans
    //!
    //! # Note
    //! - The linked tree has no spans, so the span of a gen error is found in its parsed source.

    /// Finds the span of the gen `error` in the `source`.
    ///
    /// # Note
    /// - An error of a whole schema file has no span.
    pub(crate) fn gen_span(&self, source: &str, error: &GenError) -> Option<Span> {
        let tree: SchemaFileTree = SchemaFileTree::parse_source(source).ok()?;
        match error {
            GenError::TypeNameConflict {
                second: type_name, ..
            }
            | GenError::ModNameConflict { type_name, .. }
            | GenError::DependencyTypeConflict { type_name, .. }
            | GenError::ReservedTypeName { type_name, .. }
            | GenError::StructTooLarge { type_name, .. } => Some(
                tree.type_dec_with_name(source, type_name.value())?
                    .type_name(),
            ),
            GenError::StructTooDeep {
                type_name,
                field_name,
                ..
            } => self.member_name_span(&tree, source, type_name, field_name.value()),
            GenError::ReservedModName { .. }
            | GenError::ReservedMount { .. }
            | GenError::UnsupportedDependency { .. }
            | GenError::MissingPackage { .. }
            | GenError::ModPathConflict { .. }
            | GenError::ImportLoop { .. } => None,
            GenError::ReservedCaseName {
                type_name,
                case_name,
                ..
            } => self.member_name_span(&tree, source, type_name, case_name.value()),
            GenError::FieldNameConflict {
                type_name, second, ..
            } => self.member_name_span(&tree, source, type_name, second.value()),
            GenError::CaseNameConflict {
                type_name, second, ..
            } => self.member_name_span(&tree, source, type_name, second.value()),
            GenError::CallNameConflict {
                type_name, second, ..
            } => self.member_name_span(&tree, source, type_name, second.value()),
            GenError::UnknownConfig {
                type_name,
                member_name,
                config_name,
                ..
            }
            | GenError::InvalidConfig {
                type_name,
                member_name,
                config_name,
                ..
            } => self.config_span(
                &tree,
                source,
                type_name,
                member_name.as_deref(),
                config_name,
            ),
        }
    }

    /// Finds the span of the name of the member with the `member_name` of the type with the `type_name`.
    fn member_name_span(
        &self,
        tree: &SchemaFileTree,
        source: &str,
        type_name: &TypeName,
        member_name: &str,
    ) -> Option<Span> {
        let type_dec: &TypeDecTree = tree.type_dec_with_name(source, type_name.value())?;
        Some(
            type_dec
                .member_with_name(source, member_name)?
                .member_name(),
        )
    }

    /// Finds the span of the config with the `config_name` of the type with the `type_name`.
    ///
    /// # Note
    /// - The config is of the member with the `member_name`, or of the type itself without one.
    fn config_span(
        &self,
        tree: &SchemaFileTree,
        source: &str,
        type_name: &TypeName,
        member_name: Option<&str>,
        config_name: &ConfigName,
    ) -> Option<Span> {
        let type_dec: &TypeDecTree = tree.type_dec_with_name(source, type_name.value())?;
        let config: &[ConfigTree] = match member_name {
            Some(member_name) => type_dec.member_with_name(source, member_name)?.config(),
            None => type_dec.config(),
        };
        config
            .iter()
            .find(|config: &&ConfigTree| config.name.to_text(source) == config_name.value())
            .map(|config: &ConfigTree| config.name.span())
    }
}
