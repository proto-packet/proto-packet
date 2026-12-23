use crate::{IndexedFile, LineIndex, ProjectIndex, span_holds};
use lex::lexer::Span;
use lsp_types::{
    Range, SemanticToken, SemanticTokenModifier, SemanticTokenType, SemanticTokensLegend,
};
use proto_packet_parse::{
    ConfigTree, ConfigValueTree, ImportTree, Kind, MemberTree, NameTree, ReservedItemTree,
    ReservedTree, SchemaFileTree, TypeDecTree, TypeTagTree,
};
use proto_packet_tree::{FloatType, GeneralType, IntegerType, ProbabilityType, TimeType};
use std::path::Path;

/// A tokenizer of the names of a schema file by what they name.
///
/// An editor colors the names by their meaning.
///
/// # Note
/// - A type is colored by its kind, where it is declared and where it is named.
/// - A struct is a struct, a message a class, an enum and a variant an enum, a service an
///   interface.
/// - A mod path is a namespace, and a built-in type is a type of the default library.
/// - A field or a sub-service is a property, a case an enum member, a call a method, and a config
///   name a decorator.
/// - A declaration has the `declaration` modifier.
/// - A deprecated type or member has the `deprecated` modifier wherever it is named.
/// - Keywords, comments, strings and numbers are tokens too, so an editor needs no grammar of them.
/// - So a new keyword of the language needs no change of an editor.
/// - A word of a config value is a keyword. (ex: `true`)
#[derive(Copy, Clone, Debug)]
pub(crate) struct SemanticTokenizer<'a> {
    index: &'a ProjectIndex,
}

/// The kind of a token, which is its index in the legend.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) enum TokenKind {
    /// A mod path.
    Namespace,

    /// A built-in type, or a type that isn't declared.
    Type,

    /// A message.
    Class,

    /// An enum or a variant.
    Enum,

    /// A service.
    Interface,

    /// A struct.
    Struct,

    /// A field.
    Property,

    /// A case.
    EnumMember,

    /// A call.
    Method,

    /// A config name.
    Decorator,

    /// A keyword, or a word of a config value.
    Keyword,

    /// A comment.
    Comment,

    /// A string of a config value.
    String,

    /// A tag number, an array length or a reserved tag number.
    Number,
}

impl SemanticTokenizer<'_> {
    //! Constants

    /// The `declaration` modifier.
    const DECLARATION: u32 = 1;

    /// The `deprecated` modifier.
    const DEPRECATED: u32 = 1 << 1;

    /// The `defaultLibrary` modifier.
    const DEFAULT_LIBRARY: u32 = 1 << 2;
}

impl<'a> SemanticTokenizer<'a> {
    //! Construction

    /// Creates a new [SemanticTokenizer] of the schema files of the project of the `index`.
    pub(crate) const fn new(index: &'a ProjectIndex) -> Self {
        Self { index }
    }

    /// Gets the legend of the tokens, in the order of their numbers.
    pub(crate) fn legend() -> SemanticTokensLegend {
        SemanticTokensLegend {
            token_types: vec![
                SemanticTokenType::NAMESPACE,
                SemanticTokenType::TYPE,
                SemanticTokenType::CLASS,
                SemanticTokenType::ENUM,
                SemanticTokenType::INTERFACE,
                SemanticTokenType::STRUCT,
                SemanticTokenType::PROPERTY,
                SemanticTokenType::ENUM_MEMBER,
                SemanticTokenType::METHOD,
                SemanticTokenType::DECORATOR,
                SemanticTokenType::KEYWORD,
                SemanticTokenType::COMMENT,
                SemanticTokenType::STRING,
                SemanticTokenType::NUMBER,
            ],
            token_modifiers: vec![
                SemanticTokenModifier::DECLARATION,
                SemanticTokenModifier::DEPRECATED,
                SemanticTokenModifier::DEFAULT_LIBRARY,
            ],
        }
    }
}

impl SemanticTokenizer<'_> {
    //! Tokenize

    /// Gets the tokens of the schema file at the `path`, encoded as the protocol sends them.
    pub(crate) fn tokens(&self, path: &Path) -> Vec<SemanticToken> {
        let Some(file) = self.index.file(path) else {
            return Vec::default();
        };
        self.encode(file, self.found(file).as_slice())
    }

    /// Gets the token at the byte `offset` of the schema file at the `path`, with its kind.
    pub(crate) fn token_at(&self, path: &Path, offset: usize) -> Option<(Span, TokenKind)> {
        let file: &IndexedFile = self.index.file(path)?;
        self.found(file)
            .into_iter()
            .find(|(span, _, _): &(Span, TokenKind, u32)| span_holds(*span, offset))
            .map(|(span, kind, _): (Span, TokenKind, u32)| (span, kind))
    }

    /// Gets the tokens of the `file`, in order, with their kinds and their modifiers.
    fn found(&self, file: &IndexedFile) -> Vec<(Span, TokenKind, u32)> {
        let mut found: Vec<(Span, TokenKind, u32)> = Vec::default();
        for import in &file.tree().imports {
            self.add_import(file, import, &mut found);
        }
        for type_dec in &file.tree().type_decs {
            self.add_type_dec(file, type_dec, &mut found);
        }
        self.add_lexical(file, &mut found);
        found.sort_by_key(|(span, _, _): &(Span, TokenKind, u32)| span.offset());
        found
    }

    /// Adds the tokens of the `import` of the `file` to the `found` tokens.
    fn add_import(
        &self,
        file: &IndexedFile,
        import: &ImportTree,
        found: &mut Vec<(Span, TokenKind, u32)>,
    ) {
        self.add_name(file, &import.name, found);
        if let Some(alias) = import.alias {
            let (kind, modifiers): (TokenKind, u32) = self.named_kind(file, &import.name);
            found.push((alias, kind, modifiers | Self::DECLARATION));
        }
    }

    /// Adds the tokens of the `type_dec` of the `file` to the `found` tokens.
    fn add_type_dec(
        &self,
        file: &IndexedFile,
        type_dec: &TypeDecTree,
        found: &mut Vec<(Span, TokenKind, u32)>,
    ) {
        let kind: TokenKind = self.type_dec_kind(type_dec);
        let modifiers: u32 = Self::DECLARATION | self.deprecated(type_dec.deprecated());
        found.push((type_dec.type_name(), kind, modifiers));
        self.add_config(file, type_dec.config(), found);
        let member_kind: TokenKind = self.member_kind(type_dec);
        for member in type_dec.members() {
            let kind: TokenKind = if member.is_sub_service() {
                TokenKind::Property
            } else {
                member_kind
            };
            self.add_member(file, member, kind, found);
        }
        for item in type_dec
            .reserved()
            .iter()
            .flat_map(|tree: &ReservedTree| tree.items.iter())
        {
            if let ReservedItemTree::Name(name) = item {
                found.push((*name, member_kind, 0));
            }
        }
    }

    /// Adds the tokens of the `member` of the `kind` in the `file` to the `found` tokens.
    ///
    /// # Note
    /// - The member has its name, its config and its types.
    fn add_member(
        &self,
        file: &IndexedFile,
        member: &dyn MemberTree,
        kind: TokenKind,
        found: &mut Vec<(Span, TokenKind, u32)>,
    ) {
        let modifiers: u32 = Self::DECLARATION | self.deprecated(member.deprecated());
        found.push((member.member_name(), kind, modifiers));
        self.add_config(file, member.config(), found);
        for type_tag in member.type_tags() {
            self.add_type_tag(file, type_tag, found);
        }
    }

    /// Adds the name and the value word of each statement of the `config` to the `found` tokens.
    fn add_config(
        &self,
        file: &IndexedFile,
        config: &[ConfigTree],
        found: &mut Vec<(Span, TokenKind, u32)>,
    ) {
        for statement in config {
            let span: Span = statement.name.span();
            if span.text(file.source()).contains('\n') {
                for ident in statement.name.idents() {
                    found.push((*ident, TokenKind::Decorator, 0));
                }
            } else {
                found.push((span, TokenKind::Decorator, 0));
            }
            if let ConfigValueTree::Word(word) = statement.value {
                found.push((word, TokenKind::Keyword, 0));
            }
        }
    }

    /// Adds the keywords, comments, strings and numbers of the `file` to the `found` tokens.
    ///
    /// # Note
    /// - A keyword is a name that the grammar didn't make a name of a type or a member.
    /// - A comment is a token without the end of its line.
    fn add_lexical(&self, file: &IndexedFile, found: &mut Vec<(Span, TokenKind, u32)>) {
        let mut existing: Vec<Span> = found
            .iter()
            .map(|(span, _, _): &(Span, TokenKind, u32)| *span)
            .collect();
        existing.sort_by_key(|span: &Span| span.offset());
        for token in Kind::lexer().lex(file.source()) {
            let span: Span = token.span();
            let text: &str = span.text(file.source());
            let kind: Option<TokenKind> = match token.kind() {
                Kind::LineComment => Some(TokenKind::Comment),
                Kind::String => Some(TokenKind::String),
                Kind::Digits => Some(TokenKind::Number),
                Kind::Ident if SchemaFileTree::KEYWORDS.contains(&text) => Some(TokenKind::Keyword),
                _ => None,
            };
            if let Some(kind) = kind {
                let len: u32 = text.trim_end().len() as u32;
                let trimmed: Span = Span::new(span.offset(), len);
                if len > 0 && !overlaps_any(existing.as_slice(), trimmed) {
                    found.push((trimmed, kind, 0));
                }
            }
        }
    }

    /// Adds the tokens of each name in the `type_tag` of the `file` to the `found` tokens.
    fn add_type_tag(
        &self,
        file: &IndexedFile,
        type_tag: &TypeTagTree,
        found: &mut Vec<(Span, TokenKind, u32)>,
    ) {
        for name in type_tag.names() {
            self.add_name(file, name, found);
        }
    }

    /// Adds the tokens of the `name` of the `file` to the `found` tokens.
    ///
    /// Each name of its mod path is a namespace, and its last name is its type.
    fn add_name(
        &self,
        file: &IndexedFile,
        name: &NameTree,
        found: &mut Vec<(Span, TokenKind, u32)>,
    ) {
        let Some((last, mod_names)) = name.idents().split_last() else {
            return;
        };
        for mod_name in mod_names {
            found.push((*mod_name, TokenKind::Namespace, 0));
        }
        let (kind, modifiers): (TokenKind, u32) = self.named_kind(file, name);
        found.push((*last, kind, modifiers));
    }

    /// Gets the kind and the modifiers of the type the `name` of the `file` names.
    ///
    /// # Note
    /// - A built-in type is of the default library, and a type that isn't declared is a plain type.
    fn named_kind(&self, file: &IndexedFile, name: &NameTree) -> (TokenKind, u32) {
        let text: String = name.to_text(file.source());
        if self.is_built_in(text.as_str()) {
            return (TokenKind::Type, Self::DEFAULT_LIBRARY);
        }
        let declared: Option<(&IndexedFile, &TypeDecTree)> = file
            .resolve(name)
            .and_then(|qualified: String| self.index.declaration(qualified.as_str()));
        match declared {
            Some((_, type_dec)) => (
                self.type_dec_kind(type_dec),
                self.deprecated(type_dec.deprecated()),
            ),
            None => (TokenKind::Type, 0),
        }
    }

    /// Checks if the `name` is a built-in type.
    fn is_built_in(&self, name: &str) -> bool {
        GeneralType::from_name(name).is_some()
            || IntegerType::from_name(name).is_some()
            || FloatType::from_name(name).is_some()
            || ProbabilityType::from_name(name).is_some()
            || TimeType::from_name(name).is_some()
    }

    /// Gets the kind of the `type_dec`.
    const fn type_dec_kind(&self, type_dec: &TypeDecTree) -> TokenKind {
        match type_dec {
            TypeDecTree::Struct(_) => TokenKind::Struct,
            TypeDecTree::Message(_) => TokenKind::Class,
            TypeDecTree::Enum(_) | TypeDecTree::Variant(_) => TokenKind::Enum,
            TypeDecTree::Service(_) => TokenKind::Interface,
        }
    }

    /// Gets the token kind of the members of the `type_dec`.
    ///
    /// # Note
    /// - A sub-service is a property, and not a method like a call.
    const fn member_kind(&self, type_dec: &TypeDecTree) -> TokenKind {
        match type_dec {
            TypeDecTree::Struct(_) | TypeDecTree::Message(_) => TokenKind::Property,
            TypeDecTree::Enum(_) | TypeDecTree::Variant(_) => TokenKind::EnumMember,
            TypeDecTree::Service(_) => TokenKind::Method,
        }
    }

    /// Gets the `deprecated` modifier if an element has its `deprecated` keyword.
    const fn deprecated(&self, deprecated: Option<Span>) -> u32 {
        match deprecated {
            Some(_) => Self::DEPRECATED,
            None => 0,
        }
    }

    /// Encodes the `found` tokens of the `file`, in order, as the protocol sends them.
    ///
    /// Each token is from the line and the start of the token before it.
    ///
    /// # Note
    /// - A token is on one line, since a name, a keyword, a comment, a string and a number are.
    fn encode(&self, file: &IndexedFile, found: &[(Span, TokenKind, u32)]) -> Vec<SemanticToken> {
        let lines: LineIndex<'_> = LineIndex::new(file.source());
        let (mut prev_line, mut prev_start, mut prev_end): (u32, u32, u32) = (0, 0, 0);
        let mut has_prev: bool = false;
        let mut tokens: Vec<SemanticToken> = Vec::with_capacity(found.len());
        for (span, kind, modifiers) in found {
            let range: Range = lines.range(*span);
            if range.start.line != range.end.line {
                continue;
            }
            let length: u32 = range.end.character.saturating_sub(range.start.character);
            if length == 0 {
                continue;
            }
            if has_prev
                && (range.start.line < prev_line
                    || (range.start.line == prev_line && range.start.character < prev_end))
            {
                continue;
            }
            let delta_line: u32 = range.start.line - prev_line;
            let delta_start: u32 = match delta_line {
                0 => range.start.character - prev_start,
                _ => range.start.character,
            };
            tokens.push(SemanticToken {
                delta_line,
                delta_start,
                length,
                token_type: *kind as u32,
                token_modifiers_bitset: *modifiers,
            });
            (prev_line, prev_start, prev_end) =
                (range.start.line, range.start.character, range.end.character);
            has_prev = true;
        }
        tokens
    }
}

/// Checks if `span` overlaps any span in the offset-sorted `existing` slice.
fn overlaps_any(existing: &[Span], span: Span) -> bool {
    let idx: usize = existing.partition_point(|other: &Span| other.offset() < span.end());
    existing[..idx]
        .iter()
        .rev()
        .any(|other: &Span| other.end() > span.offset())
}
