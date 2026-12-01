use crate::CompileError;
use lex::lexer::Span;
use proto_packet_link::LinkError;
use proto_packet_parse::{NameTree, SchemaFileTree, TypeTagTree};
use proto_packet_tree::{QualifiedName, TypeName};

impl CompileError {
    //! Link Spans
    //!
    //! # Note
    //! - The linked tree has no spans, so the span of a link error is found in its parsed source.

    /// Finds the span of the link `error` in the `source`.
    pub(crate) fn link_span(&self, source: &str, error: &LinkError) -> Option<Span> {
        let tree: SchemaFileTree = SchemaFileTree::parse_source(source).ok()?;
        match error {
            LinkError::UnresolvedImport { qualified_name, .. }
            | LinkError::ImportedService { qualified_name, .. } => {
                let import_name: &NameTree =
                    &tree.import_with_name(source, qualified_name.value())?.name;
                Some(import_name.span())
            }
            LinkError::UnresolvedType {
                type_name,
                member_name,
                qualified_name,
                ..
            }
            | LinkError::ServiceAsType {
                type_name,
                member_name,
                qualified_name,
                ..
            } => self.member_type_span(&tree, source, type_name, member_name, qualified_name),
            LinkError::TypeLoop {
                qualified_names, ..
            }
            | LinkError::RequiredLoop {
                qualified_names, ..
            } => {
                let type_name: &str = qualified_names.first()?.to_ref().type_name().value();
                Some(tree.type_dec_with_name(source, type_name)?.type_name())
            }
        }
    }

    /// Finds the span of the `qualified_name` in the type of the member with the `member_name`.
    ///
    /// # Note
    /// - The member is of the type with the `type_name`.
    /// - The source can name a type of its own schema file without a mod path.
    fn member_type_span(
        &self,
        tree: &SchemaFileTree,
        source: &str,
        type_name: &TypeName,
        member_name: &str,
        qualified_name: &QualifiedName,
    ) -> Option<Span> {
        let type_tags: Vec<&TypeTagTree> = tree
            .type_dec_with_name(source, type_name.value())?
            .member_with_name(source, member_name)?
            .type_tags();
        let names: Vec<&NameTree> = type_tags.into_iter().flat_map(TypeTagTree::names).collect();
        let short_name: &str = qualified_name.to_ref().type_name().value();
        self.name_span(&names, source, qualified_name.value())
            .or_else(|| self.name_span(&names, source, short_name))
    }

    /// Finds the span of the first of the `names` with the `text` in the `source`.
    fn name_span(&self, names: &[&NameTree], source: &str, text: &str) -> Option<Span> {
        names
            .iter()
            .find(|name: &&&NameTree| name.to_text(source) == text)
            .map(|name: &&NameTree| name.span())
    }
}
