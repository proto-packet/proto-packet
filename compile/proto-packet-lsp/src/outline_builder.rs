use crate::LineIndex;
use lex::lexer::Span;
use lsp_types::{DocumentSymbol, SymbolKind};
use proto_packet_parse::{MemberTree, SchemaFileTree, ServiceCallTree, TypeDecTree, TypeTagTree};

/// A builder of the outline of a schema file.
#[derive(Copy, Clone, Debug)]
pub(crate) struct OutlineBuilder<'a> {
    source: &'a str,
    lines: &'a LineIndex<'a>,
}

impl<'a> OutlineBuilder<'a> {
    //! Construction

    /// Creates a new [OutlineBuilder] of the schema file with the `source` and its `lines`.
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
        let span: Span = type_dec.span_with_comments();
        let (kind, member_kind): (SymbolKind, SymbolKind) = self.kinds(type_dec);
        let members: Vec<DocumentSymbol> = type_dec
            .members()
            .into_iter()
            .map(|member: &dyn MemberTree| {
                let kind: SymbolKind = if member.is_sub_service() {
                    SymbolKind::PROPERTY
                } else {
                    member_kind
                };
                self.member(member, kind)
            })
            .collect();
        self.symbol(type_dec.type_name(), None, kind, span, Some(members))
    }

    /// Gets the symbol kind of the `type_dec`, and the symbol kind of its members.
    ///
    /// # Note
    /// - A sub-service is a property, and not a method like a call.
    const fn kinds(&self, type_dec: &TypeDecTree) -> (SymbolKind, SymbolKind) {
        match type_dec {
            TypeDecTree::Struct(_) => (SymbolKind::STRUCT, SymbolKind::FIELD),
            TypeDecTree::Message(_) => (SymbolKind::CLASS, SymbolKind::FIELD),
            TypeDecTree::Enum(_) | TypeDecTree::Variant(_) => {
                (SymbolKind::ENUM, SymbolKind::ENUM_MEMBER)
            }
            TypeDecTree::Service(_) => (SymbolKind::INTERFACE, SymbolKind::METHOD),
        }
    }

    /// Builds the symbol of the `member` of the `kind`, which spans its name to its tag or types.
    fn member(&self, member: &dyn MemberTree, kind: SymbolKind) -> DocumentSymbol {
        let name: Span = member.member_name();
        let end: Span = member
            .tag_number()
            .or_else(|| member.type_tags().last().map(|type_tag| type_tag.span()))
            .unwrap_or(name);
        let detail: String = self.member_detail(member);
        self.symbol(name, Some(detail), kind, name.combine(end), None)
    }

    /// Gets the detail of the `member`. (ex: `u8 = 1`)
    ///
    /// # Note
    /// - The types of a call are its request and its response. (ex: `A returns B`)
    /// - The type of a sub-service is its service. (ex: `Carts`)
    fn member_detail(&self, member: &dyn MemberTree) -> String {
        let returns: String = format!(" {} ", ServiceCallTree::RETURNS_KEYWORD);
        let mut parts: Vec<String> = Vec::default();
        let types: Vec<&str> = member
            .type_tags()
            .into_iter()
            .map(|type_tag: &TypeTagTree| self.text(type_tag.span()))
            .collect();
        if !types.is_empty() {
            parts.push(types.join(returns.as_str()));
        }
        if let Some(tag_number) = member.tag_number() {
            parts.push(format!("= {}", self.text(tag_number)));
        }
        parts.join(" ")
    }

    /// Builds the symbol with the `name`, the `detail`, the `kind` and the `children`, at the
    /// `span`.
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
