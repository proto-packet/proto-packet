use crate::{IndexedFile, LineIndex, ProjectIndex};
use lex::lexer::{Span, Token};
use lsp_types::{CompletionItem, CompletionItemKind, CompletionTextEdit, Range, TextEdit};
use proto_packet_parse::{ImportTree, Kind, ServiceCallTree, TypeDecTree, TypeTagTree};
use proto_packet_tree::{FloatType, GeneralType, IntegerType, ProbabilityType, TimeType};
use std::path::Path;

/// A completer of the type names of a schema file.
///
/// A type name is completed in an import, and in the type of a field, a case, a call or a
/// sub-service.
#[derive(Copy, Clone, Debug)]
pub(crate) struct TypeCompleter<'a> {
    index: &'a ProjectIndex,
}

/// The place of a name that is being written.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
enum Place {
    /// The name of an import.
    Import,

    /// A type, which can be `box`ed after a `:` when `is_boxable`.
    Type { is_boxable: bool },
}

impl<'a> TypeCompleter<'a> {
    //! Construction

    /// Creates a new [TypeCompleter] with the types of the project of the `index`.
    pub(crate) const fn new(index: &'a ProjectIndex) -> Self {
        Self { index }
    }
}

impl TypeCompleter<'_> {
    //! Complete

    /// Gets the completions of the name being written at the `offset` of the file at the `path`.
    ///
    /// # Note
    /// - An import completes the qualified name of each type of the other schema files.
    /// - A type that is imported already isn't completed.
    /// - A type completes the built-in types, and the types of the schema file and its imports.
    /// - A type also completes the types of the other schema files, which add their import.
    /// - Anywhere else has no completions.
    pub(crate) fn complete(&self, path: &Path, offset: usize) -> Vec<CompletionItem> {
        let Some(file) = self.index.file(path) else {
            return Vec::default();
        };
        let Some((partial, place)) = self.partial(file, offset) else {
            return Vec::default();
        };
        let range: Range = LineIndex::new(file.source()).range(partial);
        let mut items: Vec<CompletionItem> = Vec::default();
        match place {
            Place::Import => self.add_imports(file, range, &mut items),
            Place::Type { is_boxable } => {
                self.add_local_types(file, range, &mut items);
                self.add_built_in_types(is_boxable, range, &mut items);
                let partial_text: &str = partial.text(file.source());
                self.add_project_types(file, partial_text, range, &mut items);
            }
        }
        items
    }

    /// Gets the span of the name being written at the byte `offset` of the `file`, and its place.
    ///
    /// # Note
    /// - The name is the name chars right before the offset, which can be none.
    fn partial(&self, file: &IndexedFile, offset: usize) -> Option<(Span, Place)> {
        let before: &str = file.source().get(..offset)?;
        if is_in_comment_or_string(before) {
            return None;
        }
        let line: &str = before.rsplit('\n').next().unwrap_or(before);
        let rest: &str =
            line.trim_end_matches(|c: char| c.is_ascii_alphanumeric() || "_.".contains(c));
        let len: usize = line.len() - rest.len();
        let before_len: usize = offset - len;
        let place: Place = self.place(file.source(), before_len, rest.trim_end())?;
        Some((Span::new(before_len as u32, len as u32), place))
    }

    /// Gets the place of a name after the `rest` of its line.
    fn place(&self, source: &str, before_len: usize, rest: &str) -> Option<Place> {
        let ends_with_word = |word: &str| {
            rest.strip_suffix(word).is_some_and(|before: &str| {
                !before.ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
            })
        };
        if rest.trim_start() == ImportTree::KEYWORD {
            Some(Place::Import)
        } else if rest.ends_with(':') {
            Some(Place::Type { is_boxable: true })
        } else if rest.ends_with('<') {
            matches!(
                enclosing_angle_keyword(source, before_len),
                Some(
                    TypeTagTree::SET_KEYWORD
                        | TypeTagTree::MAP_KEYWORD
                        | TypeTagTree::OPTION_KEYWORD
                )
            )
            .then_some(Place::Type { is_boxable: false })
        } else if rest.ends_with(',') {
            matches!(
                enclosing_angle_keyword(source, before_len),
                Some(TypeTagTree::MAP_KEYWORD)
            )
            .then_some(Place::Type { is_boxable: false })
        } else if rest.ends_with(']')
            || ends_with_word(ServiceCallTree::RETURNS_KEYWORD)
            || ends_with_word(TypeTagTree::BOX_KEYWORD)
        {
            Some(Place::Type { is_boxable: false })
        } else {
            None
        }
    }

    /// Adds the qualified name of each type of the other schema files to the `items`.
    ///
    /// A type that the `file` imports already isn't added.
    fn add_imports(&self, file: &IndexedFile, range: Range, items: &mut Vec<CompletionItem>) {
        for (other, type_dec) in self.other_types(file) {
            let type_name: &str = type_dec.type_name().text(other.source());
            let qualified: String = other.qualified(type_name);
            if !self.is_imported(file, qualified.as_str()) {
                items.push(self.item(qualified, self.kind(type_dec), None, "0", range));
            }
        }
    }

    /// Adds the types of the `file` and its imports to the `items`.
    fn add_local_types(&self, file: &IndexedFile, range: Range, items: &mut Vec<CompletionItem>) {
        for type_dec in &file.tree().type_decs {
            let type_name: &str = type_dec.type_name().text(file.source());
            items.push(self.item(type_name.to_string(), self.kind(type_dec), None, "0", range));
        }
        for import in &file.tree().imports {
            let qualified: String = import.name.to_text(file.source());
            let kind: CompletionItemKind = self
                .index
                .declaration(qualified.as_str())
                .map_or(CompletionItemKind::CLASS, |(_, type_dec)| {
                    self.kind(type_dec)
                });
            let local: String = file.import_name(import).to_string();
            items.push(self.item(local, kind, Some(qualified), "0", range));
        }
    }

    /// Adds the built-in types to the `items`, with `box` when it `is_boxable`.
    fn add_built_in_types(&self, is_boxable: bool, range: Range, items: &mut Vec<CompletionItem>) {
        let names = GeneralType::ALL
            .iter()
            .map(|t: &GeneralType| t.name())
            .chain(IntegerType::ALL.iter().map(|t: &IntegerType| t.name()))
            .chain(FloatType::ALL.iter().map(|t: &FloatType| t.name()))
            .chain(
                ProbabilityType::ALL
                    .iter()
                    .map(|t: &ProbabilityType| t.name()),
            )
            .chain(TimeType::ALL.iter().map(|t: &TimeType| t.name()))
            .chain([
                TypeTagTree::SET_KEYWORD,
                TypeTagTree::MAP_KEYWORD,
                TypeTagTree::OPTION_KEYWORD,
                TypeTagTree::FIXED_KEYWORD,
            ])
            .chain(is_boxable.then_some(TypeTagTree::BOX_KEYWORD));
        for name in names {
            items.push(self.item(
                name.to_string(),
                CompletionItemKind::KEYWORD,
                None,
                "1",
                range,
            ));
        }
    }

    /// Adds the types of the other schema files to the `items`.
    ///
    /// # Note
    /// - A type is its name with an edit that imports it.
    /// - It is its qualified name when the name is qualified, or a type of the file has its name.
    /// - Already imported types are also offered when the typed qualified prefix matches them.
    fn add_project_types(
        &self,
        file: &IndexedFile,
        partial_text: &str,
        range: Range,
        items: &mut Vec<CompletionItem>,
    ) {
        let is_qualified: bool = partial_text.contains('.');
        for (other, type_dec) in self.other_types(file) {
            let type_name: &str = type_dec.type_name().text(other.source());
            let qualified: String = other.qualified(type_name);
            let is_imported: bool = self.is_imported(file, qualified.as_str());
            if is_imported && !(is_qualified && qualified.starts_with(partial_text)) {
                continue;
            }
            let kind: CompletionItemKind = self.kind(type_dec);
            if is_qualified || file.is_local_name(type_name) {
                items.push(self.item(qualified, kind, None, "2", range));
            } else {
                let import: TextEdit = file.import_edit(qualified.as_str());
                let mut item: CompletionItem =
                    self.item(type_name.to_string(), kind, Some(qualified), "2", range);
                item.additional_text_edits = Some(vec![import]);
                items.push(item);
            }
        }
    }

    /// Gets each type declaration of the schema files of the project other than the `file`.
    ///
    /// # Note
    /// - The types of the dependencies are here too.
    fn other_types<'f>(
        &'f self,
        file: &'f IndexedFile,
    ) -> impl Iterator<Item = (&'f IndexedFile, &'f TypeDecTree)> {
        self.index
            .all_files()
            .filter(move |other: &&IndexedFile| other.path() != file.path())
            .flat_map(|other: &IndexedFile| {
                other
                    .tree()
                    .type_decs
                    .iter()
                    .map(move |type_dec: &TypeDecTree| (other, type_dec))
            })
    }

    /// Checks if the `file` imports the type with the `qualified` name.
    fn is_imported(&self, file: &IndexedFile, qualified: &str) -> bool {
        file.tree()
            .imports
            .iter()
            .any(|import: &ImportTree| import.name.to_text(file.source()) == qualified)
    }

    /// Gets the completion item kind of the `type_dec`.
    const fn kind(&self, type_dec: &TypeDecTree) -> CompletionItemKind {
        match type_dec {
            TypeDecTree::Struct(_) => CompletionItemKind::STRUCT,
            TypeDecTree::Message(_) => CompletionItemKind::CLASS,
            TypeDecTree::Enum(_) | TypeDecTree::Variant(_) => CompletionItemKind::ENUM,
            TypeDecTree::Service(_) => CompletionItemKind::INTERFACE,
        }
    }

    /// Creates the completion item that replaces the `range` with the `label`.
    ///
    /// The item has the `kind` and the `detail`, and it is sorted in the `group`.
    fn item(
        &self,
        label: String,
        kind: CompletionItemKind,
        detail: Option<String>,
        group: &str,
        range: Range,
    ) -> CompletionItem {
        CompletionItem {
            sort_text: Some(format!("{group}{label}")),
            text_edit: Some(CompletionTextEdit::Edit(TextEdit::new(
                range,
                label.clone(),
            ))),
            label,
            kind: Some(kind),
            detail,
            ..CompletionItem::default()
        }
    }
}

/// Checks if the end of `before` is inside a line comment or a string literal.
pub(crate) fn is_in_comment_or_string(before: &str) -> bool {
    let line: &str = before.rsplit('\n').next().unwrap_or(before);
    let bytes: &[u8] = line.as_bytes();
    let mut index: usize = 0;
    let mut in_string: bool = false;
    while index < bytes.len() {
        if in_string {
            if bytes[index] == b'\\' {
                index += 2;
                continue;
            }
            if bytes[index] == b'"' {
                in_string = false;
            }
            index += 1;
        } else if bytes[index] == b'"' {
            in_string = true;
            index += 1;
        } else if bytes[index] == b'/' && bytes.get(index + 1) == Some(&b'/') {
            return true;
        } else {
            index += 1;
        }
    }
    in_string
}

/// Gets the keyword right before the unmatched `<` enclosing `before_len`.
fn enclosing_angle_keyword(source: &str, before_len: usize) -> Option<&str> {
    let tokens: Vec<Token<Kind>> = Kind::lexer()
        .lex(&source[..before_len])
        .into_iter()
        .filter(|token: &Token<Kind>| {
            !matches!(
                token.kind(),
                Kind::Whitespace | Kind::LineComment | Kind::EndOfFile
            )
        })
        .collect();
    let mut depth: usize = 0;
    for index in (0..tokens.len()).rev() {
        match tokens[index].kind() {
            Kind::RAngle => depth += 1,
            Kind::LAngle => {
                if depth == 0 {
                    return index
                        .checked_sub(1)
                        .filter(|prev: &usize| tokens[*prev].kind() == Kind::Ident)
                        .map(|prev: usize| tokens[prev].span().text(source));
                }
                depth -= 1;
            }
            Kind::Semi | Kind::LBrace | Kind::RBrace => return None,
            _ => {}
        }
    }
    None
}
