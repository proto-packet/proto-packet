use crate::LineIndex;
use lex::lexer::Span;
use lsp_types::{DocumentSymbol, SymbolKind};
use proto_packet_parse::{MemberTree, SchemaFileTree, ServiceCallTree, TypeDecTree, TypeTagTree};

/// A builder of the outline of a schema file: its types, with their fields, cases & calls.
#[derive(Copy, Clone, Debug)]
pub(crate) struct OutlineBuilder<'a> {
    source: &'a str,
    lines: &'a LineIndex<'a>,
}

impl OutlineBuilder<'_> {
    //! Constants

    /// The start of a comment, which the span of a comment leaves out.
    const COMMENT_START: &'static str = "//";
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
            Some(first) => self.whole_comment(*first).combine(type_dec.span()),
            None => type_dec.span(),
        };
        let (kind, member_kind): (SymbolKind, SymbolKind) = self.kinds(type_dec);
        let members: Vec<DocumentSymbol> = type_dec
            .members()
            .into_iter()
            .map(|member: &dyn MemberTree| self.member(member, member_kind))
            .collect();
        self.symbol(type_dec.type_name(), None, kind, span, Some(members))
    }

    /// Gets the span of the `comment` from its start, where its own span is only its text.
    fn whole_comment(&self, comment: Span) -> Span {
        let start: u32 = Self::COMMENT_START.len() as u32;
        Span::new(comment.offset() - start, comment.len() + start)
    }

    /// Gets the symbol kind of the `type_dec`, & the symbol kind of its members.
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

    /// Gets the detail of the `member`: its types & its tag number. (ex: `u8 = 1`)
    ///
    /// # Note
    /// - The types of a call are its request & its response. (ex: `A returns B`)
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
