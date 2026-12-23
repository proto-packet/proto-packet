use crate::{IndexedFile, LineIndex, is_in_comment_or_string};
use lex::lexer::{Span, Token};
use lsp_types::{CompletionItem, CompletionItemKind, CompletionTextEdit, Range, TextEdit};
use proto_packet_gen::Language;
use proto_packet_parse::{ConfigTree, ImportTree, Kind, ReservedTree, StructTree, TypeDecTree};

/// A completer of the keywords and the config names of a schema file.
///
/// # Note
/// - A keyword is completed at the start of a statement, where the language has it.
/// - A config name is completed after `config`.
#[derive(Copy, Clone, Debug)]
pub(crate) struct KeywordCompleter<'a> {
    file: &'a IndexedFile,
}

/// The place of a word that is being written.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
enum Place {
    /// A statement of the file, where an import goes when `is_import_next`.
    File { is_import_next: bool },

    /// The type declaration after a `deprecated` of the file.
    Deprecated,

    /// A statement of the body of a type, before its members when `is_leading`.
    Body { is_struct: bool, is_leading: bool },

    /// A statement of the config block of a member.
    MemberConfig,

    /// The name of a config.
    ConfigName,
}

/// The statements before a word that is being written, as they are read.
#[derive(Clone, Debug, Default)]
struct Statements<'a> {
    depth: usize,
    is_start: bool,
    is_type_seen: bool,
    type_keyword: Option<&'a str>,
    body_keyword: Option<&'a str>,
    has_member: bool,
}

impl<'a> KeywordCompleter<'a> {
    //! Construction

    /// Creates a new [KeywordCompleter] of the `file`.
    pub(crate) const fn new(file: &'a IndexedFile) -> Self {
        Self { file }
    }
}

impl KeywordCompleter<'_> {
    //! Complete

    /// Gets the completions of the word being written at the byte `offset`.
    pub(crate) fn complete(&self, offset: usize) -> Vec<CompletionItem> {
        let Some(partial) = self.partial(offset) else {
            return Vec::default();
        };
        let range: Range = LineIndex::new(self.file.source()).range(partial);
        match self.place(partial.offset() as usize) {
            Some(Place::ConfigName) => self.config_names(range),
            Some(place) => self.keywords(place, range),
            None => Vec::default(),
        }
    }

    /// Gets the span of the word being written at the byte `offset`, which can be empty.
    fn partial(&self, offset: usize) -> Option<Span> {
        let before: &str = self.file.source().get(..offset)?;
        if is_in_comment_or_string(before) {
            return None;
        }
        let rest: &str =
            before.trim_end_matches(|c: char| c.is_ascii_alphanumeric() || "_.".contains(c));
        let len: usize = before.len() - rest.len();
        Some(Span::new((offset - len) as u32, len as u32))
    }

    /// Gets the place of a word that starts at the byte `start`.
    fn place(&self, start: usize) -> Option<Place> {
        let source: &str = self.file.source();
        let tokens: Vec<Token<Kind>> = Kind::lexer()
            .lex(&source[..start])
            .into_iter()
            .filter(|token: &Token<Kind>| {
                !matches!(
                    token.kind(),
                    Kind::Whitespace | Kind::LineComment | Kind::EndOfFile
                )
            })
            .collect();
        let mut statements: Statements<'_> = Statements::new();
        for token in &tokens {
            statements.read(token.kind(), token.span().text(source));
        }
        let last: Option<&str> = tokens
            .last()
            .filter(|token: &&Token<Kind>| token.kind() == Kind::Ident)
            .map(|token: &Token<Kind>| token.span().text(source));
        let is_word_start: bool = tokens.len() < 2
            || matches!(
                tokens[tokens.len() - 2].kind(),
                Kind::Semi | Kind::LBrace | Kind::RBrace
            );
        statements.place(last, is_word_start)
    }

    /// Gets the keywords of the `place`, which replace the `range`.
    fn keywords(&self, place: Place, range: Range) -> Vec<CompletionItem> {
        let keywords: Vec<&str> = match place {
            Place::File { is_import_next } => is_import_next
                .then_some(ImportTree::KEYWORD)
                .into_iter()
                .chain(TypeDecTree::KEYWORDS)
                .chain([TypeDecTree::DEPRECATED_KEYWORD])
                .collect(),
            Place::Deprecated => TypeDecTree::KEYWORDS.to_vec(),
            Place::Body {
                is_struct,
                is_leading,
            } => is_leading
                .then_some(ConfigTree::KEYWORD)
                .into_iter()
                .chain((is_leading && !is_struct).then_some(ReservedTree::KEYWORD))
                .chain([TypeDecTree::DEPRECATED_KEYWORD])
                .collect(),
            Place::MemberConfig => vec![ConfigTree::KEYWORD],
            Place::ConfigName => Vec::default(),
        };
        keywords
            .into_iter()
            .enumerate()
            .map(|(order, keyword): (usize, &str)| {
                self.item(keyword, CompletionItemKind::KEYWORD, None, order, range)
            })
            .collect()
    }

    /// Gets the names of the configs the generators read, which replace the `range`.
    fn config_names(&self, range: Range) -> Vec<CompletionItem> {
        Language::ALL
            .iter()
            .enumerate()
            .map(|(order, language): (usize, &Language)| {
                let detail: String = language.name().to_string();
                let kind: CompletionItemKind = CompletionItemKind::PROPERTY;
                self.item(language.name_config(), kind, Some(detail), order, range)
            })
            .collect()
    }

    /// Creates the completion item that replaces the `range` with the `label`.
    ///
    /// The item has the `kind` and the `detail`, and it is listed in the `order`.
    fn item(
        &self,
        label: &str,
        kind: CompletionItemKind,
        detail: Option<String>,
        order: usize,
        range: Range,
    ) -> CompletionItem {
        CompletionItem {
            label: label.to_string(),
            kind: Some(kind),
            detail,
            sort_text: Some(format!("{order:02}")),
            text_edit: Some(CompletionTextEdit::Edit(TextEdit::new(
                range,
                label.to_string(),
            ))),
            ..CompletionItem::default()
        }
    }
}

impl Statements<'_> {
    //! Construction

    /// Creates the [Statements] of the start of a schema file.
    fn new() -> Self {
        Self {
            is_start: true,
            ..Self::default()
        }
    }
}

impl<'a> Statements<'a> {
    //! Read

    /// Reads the next token, of the `kind` and with the `text`.
    fn read(&mut self, kind: Kind, text: &'a str) {
        match kind {
            Kind::LBrace => self.open(),
            Kind::RBrace => self.depth = self.depth.saturating_sub(1),
            Kind::Ident if self.is_start => self.start(text),
            Kind::Ident if self.depth == 0 && TypeDecTree::KEYWORDS.contains(&text) => {
                self.type_keyword = Some(text);
            }
            _ => {}
        }
        self.is_start = matches!(kind, Kind::Semi | Kind::LBrace | Kind::RBrace);
    }

    /// Reads a `{`, which opens a body.
    fn open(&mut self) {
        self.depth += 1;
        if self.depth == 1 {
            self.body_keyword = self.type_keyword.take();
            self.has_member = false;
        }
    }

    /// Reads the first word of a statement, with the `text`.
    fn start(&mut self, text: &'a str) {
        match self.depth {
            0 => {
                self.is_type_seen |= text != ImportTree::KEYWORD;
                self.type_keyword = TypeDecTree::KEYWORDS.contains(&text).then_some(text);
            }
            1 => self.has_member |= text != ConfigTree::KEYWORD && text != ReservedTree::KEYWORD,
            _ => {}
        }
    }

    /// Gets the place of a word after the statements.
    ///
    /// The `last` word is the last token when it is a name, and `is_word_start` when it starts a
    /// statement.
    fn place(&self, last: Option<&str>, is_word_start: bool) -> Option<Place> {
        if self.is_start {
            return match self.depth {
                0 => Some(Place::File {
                    is_import_next: !self.is_type_seen,
                }),
                1 => Some(Place::Body {
                    is_struct: self.body_keyword == Some(StructTree::KEYWORD),
                    is_leading: !self.has_member,
                }),
                2 => Some(Place::MemberConfig),
                _ => None,
            };
        }
        match last {
            Some(ConfigTree::KEYWORD) if is_word_start => Some(Place::ConfigName),
            Some(TypeDecTree::DEPRECATED_KEYWORD) if is_word_start && self.depth == 0 => {
                Some(Place::Deprecated)
            }
            _ => None,
        }
    }
}
