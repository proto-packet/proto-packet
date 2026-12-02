use crate::LineIndex;
use lex::lexer::Span;
use lsp_types::{DocumentSymbol, SymbolKind};
use proto_packet_parse::{SchemaFileTree, TypeDecTree};

/// A builder of the outline of a schema file: its types, with their fields, cases & calls.
#[derive(Copy, Clone, Debug)]
pub(crate) struct OutlineBuilder<'a> {
    source: &'a str,
    lines: &'a LineIndex<'a>,
}

impl<'a> OutlineBuilder<'a> {
    //! Construction

    /// Creates a new [OutlineBuilder] of the schema file with the `source` & its `lines`.
    pub(crate) const fn new(source: &'a str, lines: &'a LineIndex<'a>) -> Self {
        Self { source, lines }
    }
}

impl OutlineBuilder<'_> {
    //! Build

    /// Builds the outline of the `tree`, with a symbol for each type declaration.
    pub(crate) fn build(&self, tree: &SchemaFileTree) -> Vec<DocumentSymbol> {
        tree.type_decs
            .iter()
            .map(|type_dec: &TypeDecTree| self.type_dec(type_dec))
            .collect()
    }

    /// Builds the symbol of the `type_dec`, which spans its comments too.
    fn type_dec(&self, type_dec: &TypeDecTree) -> DocumentSymbol {
        let span: Span = match type_dec.comments().first() {
            Some(first) => first.combine(type_dec.span()),
            None => type_dec.span(),
        };
        let (kind, members): (SymbolKind, Vec<DocumentSymbol>) = match type_dec {
            TypeDecTree::Struct(structure) => (
                SymbolKind::STRUCT,
                structure
                    .members
                    .iter()
                    .map(|field| {
                        let detail: String = self.text(field.type_tag.span()).to_string();
                        let span: Span = field.field_name.combine(field.type_tag.span());
                        self.member(field.field_name, detail, SymbolKind::FIELD, span)
                    })
                    .collect(),
            ),
            TypeDecTree::Message(message) => (
                SymbolKind::CLASS,
                message
                    .members
                    .iter()
                    .map(|field| {
                        let detail: String = format!(
                            "{} = {}",
                            self.text(field.type_tag.span()),
                            self.text(field.tag_number)
                        );
                        let span: Span = field.field_name.combine(field.tag_number);
                        self.member(field.field_name, detail, SymbolKind::FIELD, span)
                    })
                    .collect(),
            ),
            TypeDecTree::Enum(enumeration) => (
                SymbolKind::ENUM,
                enumeration
                    .members
                    .iter()
                    .map(|case| {
                        let detail: String = format!("= {}", self.text(case.tag_number));
                        let span: Span = case.case_name.combine(case.tag_number);
                        self.member(case.case_name, detail, SymbolKind::ENUM_MEMBER, span)
                    })
                    .collect(),
            ),
            TypeDecTree::Variant(variant) => (
                SymbolKind::ENUM,
                variant
                    .members
                    .iter()
                    .map(|case| {
                        let detail: String = match &case.type_tag {
                            Some(type_tag) => format!(
                                "{} = {}",
                                self.text(type_tag.span()),
                                self.text(case.tag_number)
                            ),
                            None => format!("= {}", self.text(case.tag_number)),
                        };
                        let span: Span = case.case_name.combine(case.tag_number);
                        self.member(case.case_name, detail, SymbolKind::ENUM_MEMBER, span)
                    })
                    .collect(),
            ),
            TypeDecTree::Service(service) => (
                SymbolKind::INTERFACE,
                service
                    .members
                    .iter()
                    .map(|call| {
                        let detail: String = format!(
                            "{} returns {}",
                            self.text(call.request.span()),
                            self.text(call.response.span())
                        );
                        let span: Span = call.call_name.combine(call.response.span());
                        self.member(call.call_name, detail, SymbolKind::METHOD, span)
                    })
                    .collect(),
            ),
        };
        self.symbol(type_dec.type_name(), None, kind, span, Some(members))
    }

    /// Builds the symbol of a member with the `name`, the `detail` & the `kind`, at the `span`.
    fn member(&self, name: Span, detail: String, kind: SymbolKind, span: Span) -> DocumentSymbol {
        self.symbol(name, Some(detail), kind, span, None)
    }

    /// Builds the symbol with the `name`, the `detail`, the `kind` & the `children`, at the `span`.
    #[expect(deprecated, reason = "a symbol has the deprecated `deprecated` field")]
    fn symbol(
        &self,
        name: Span,
        detail: Option<String>,
        kind: SymbolKind,
        span: Span,
        children: Option<Vec<DocumentSymbol>>,
    ) -> DocumentSymbol {
        DocumentSymbol {
            name: self.text(name).to_string(),
            detail,
            kind,
            tags: None,
            deprecated: None,
            range: self.lines.range(span),
            selection_range: self.lines.range(name),
            children,
        }
    }

    /// Gets the text of the `span`.
    fn text(&self, span: Span) -> &str {
        span.text(self.source)
    }
}
