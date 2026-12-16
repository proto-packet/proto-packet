use crate::{IndexedFile, LineIndex, ProjectIndex, SchemaFileChecker, spans_overlap};
use lex::lexer::{Span, Token};
use lsp_types::{Position, Range, TextEdit};
use proto_packet_compile::Finding;
use proto_packet_link::LinkWarning;
use proto_packet_parse::{
    ImportTree, Kind, MemberTree, ParseError, ParseErrorReason, ReservedItemTree, ReservedTree,
    SchemaFileTree, TypeDecTree,
};
use proto_packet_validate::{SchemaFileValidator, ValidateError, ValidateErrorReason};
use std::path::Path;

/// A fix of an error in a schema file: its title & its edit.
#[derive(Clone, Debug)]
pub(crate) struct QuickFix {
    title: String,
    edit: TextEdit,
    is_preferred: bool,
}

impl QuickFix {
    //! Properties

    /// Gets the title.
    pub(crate) fn title(&self) -> &str {
        self.title.as_str()
    }

    /// Gets the edit.
    pub(crate) const fn edit(&self) -> &TextEdit {
        &self.edit
    }

    /// Checks if the fix is the one to choose, when it is the only fix of its error.
    pub(crate) const fn is_preferred(&self) -> bool {
        self.is_preferred
    }
}

/// A finder of the fixes of the errors in the schema files of a project.
#[derive(Copy, Clone, Debug)]
pub(crate) struct QuickFixer<'a> {
    index: &'a ProjectIndex,
    warnings: &'a [LinkWarning],
}

impl<'a> QuickFixer<'a> {
    //! Construction

    /// Creates a new [QuickFixer] with the types of the project of the `index`.
    ///
    /// # Note
    /// - The `warnings` are of the schema file the fixes are of, from the last check.
    pub(crate) const fn new(index: &'a ProjectIndex, warnings: &'a [LinkWarning]) -> Self {
        Self { index, warnings }
    }
}

impl QuickFixer<'_> {
    //! Fix

    /// Gets the fixes of the errors in the `span` of the schema file at the `path`.
    ///
    /// # Note
    /// - An unknown built-in type that is a typo of one is changed to it.
    /// - An unknown type that a schema file of the project declares is imported.
    /// - Each schema file that declares the type has its own fix.
    /// - An unused import is removed, with the blank lines after it when it is the only one.
    /// - A message field or a case without a tag number gets the next one of its type.
    /// - The next tag number is after the highest one that is used or reserved.
    pub(crate) fn fixes(&self, path: &Path, span: Span) -> Vec<QuickFix> {
        let Some(file) = self.index.file(path) else {
            return Vec::default();
        };
        let mut fixes: Vec<QuickFix> = Vec::default();
        self.add_suggestions(file, span, &mut fixes);
        self.add_imports(file, span, &mut fixes);
        self.add_import_removals(file, span, &mut fixes);
        self.add_tag_numbers(file, span, &mut fixes);
        fixes
    }

    /// Adds a fix that changes each unknown type in the `span` of the `file` to the `fixes`.
    ///
    /// The unknown type is changed to the built-in type it is a typo of.
    fn add_suggestions(&self, file: &IndexedFile, span: Span, fixes: &mut Vec<QuickFix>) {
        let Err(errors) =
            SchemaFileValidator::new(file.source(), &SchemaFileChecker::config_mods())
                .validate(file.tree())
        else {
            return;
        };
        let lines: LineIndex<'_> = LineIndex::new(file.source());
        for error in errors
            .iter()
            .filter(|error: &&ValidateError| spans_overlap(error.span(), span))
        {
            if let ValidateErrorReason::UnknownType {
                suggestion: Some(suggestion),
                ..
            } = error.reason()
            {
                fixes.push(QuickFix {
                    title: format!("Change to `{suggestion}`"),
                    edit: TextEdit::new(lines.range(error.span()), suggestion.to_string()),
                    is_preferred: true,
                });
            }
        }
    }

    /// Adds a fix that imports each unknown type in the `span` of the `file` to the `fixes`.
    ///
    /// The type is imported from each other schema file that declares a type with its name.
    fn add_imports(&self, file: &IndexedFile, span: Span, fixes: &mut Vec<QuickFix>) {
        for name in file.names() {
            let [ident] = name.idents() else {
                continue;
            };
            let local: &str = ident.text(file.source());
            if !spans_overlap(name.span(), span) || !is_named(local) || file.resolve(name).is_some()
            {
                continue;
            }
            let declared: Vec<String> = self.declared(file, local);
            for qualified in &declared {
                fixes.push(QuickFix {
                    title: format!("Import `{qualified}`"),
                    edit: file.import_edit(qualified.as_str()),
                    is_preferred: declared.len() == 1,
                });
            }
        }
    }

    /// Adds a fix that removes each unused import in the `span` of the `file` to the `fixes`.
    fn add_import_removals(&self, file: &IndexedFile, span: Span, fixes: &mut Vec<QuickFix>) {
        let lines: LineIndex<'_> = LineIndex::new(file.source());
        for warning in self.warnings {
            let LinkWarning::UnusedImport { qualified_name, .. } = warning else {
                continue;
            };
            let Some(warning_span) = warning.span_in(file.source()) else {
                continue;
            };
            if !spans_overlap(warning_span, span) {
                continue;
            }
            let Some(import) = file
                .tree()
                .imports
                .iter()
                .find(|import: &&ImportTree| import.name.span() == warning_span)
            else {
                continue;
            };
            let range: Range = self.import_removal_range(file, &lines, import);
            fixes.push(QuickFix {
                title: format!("Remove the unused import `{qualified_name}`"),
                edit: TextEdit::new(range, String::default()),
                is_preferred: true,
            });
        }
    }

    /// Gets the edit range that removes the `import` from the `file`.
    fn import_removal_range(
        &self,
        file: &IndexedFile,
        lines: &LineIndex<'_>,
        import: &ImportTree,
    ) -> Range {
        let source: &str = file.source();
        let import_range: Range = lines.range(import.span);
        let start_line: u32 = import_range.start.line;
        let end_line: u32 = import_range.end.line;
        let before_empty: bool = lines
            .line_bounds(start_line)
            .is_some_and(|(line_start, _)| {
                source[line_start..import.span.offset() as usize]
                    .trim()
                    .is_empty()
            });
        let after_empty: bool = lines.line_bounds(end_line).is_some_and(|(_, line_end)| {
            source[import.span.end() as usize..line_end]
                .trim()
                .is_empty()
        });
        if before_empty && after_empty {
            let last_line: u32 = match file.tree().imports.len() {
                1 => end_line + lines.blank_lines_after(end_line),
                _ => end_line,
            };
            return Range::new(Position::new(start_line, 0), lines.after_line(last_line));
        }
        let mut start: usize = import.span.offset() as usize;
        let mut end: usize = import.span.end() as usize;
        let trailing: usize = source[end..]
            .bytes()
            .take_while(|byte: &u8| matches!(byte, b' ' | b'\t'))
            .count();
        if trailing > 0 {
            end += trailing;
        } else if !before_empty {
            let leading: usize = source[..start]
                .bytes()
                .rev()
                .take_while(|byte: &u8| matches!(byte, b' ' | b'\t'))
                .count();
            start -= leading;
        }
        lines.range(Span::new(start as u32, (end - start) as u32))
    }

    /// Adds a fix that gives a member in the `span` of the `file` a tag number to the `fixes`.
    ///
    /// A member is a message field or a case without a tag number.
    fn add_tag_numbers(&self, file: &IndexedFile, span: Span, fixes: &mut Vec<QuickFix>) {
        let (_, errors): (SchemaFileTree, Vec<ParseError>) =
            SchemaFileTree::parse_source_partial(file.source());
        for error in errors.iter().filter(|error: &&ParseError| {
            matches!(
                error.reason(),
                ParseErrorReason::MissingFieldTagNumber | ParseErrorReason::MissingCaseTagNumber
            ) && spans_overlap(error.span(), span)
        }) {
            let Some(type_dec) = file
                .tree()
                .type_decs
                .iter()
                .find(|type_dec: &&TypeDecTree| spans_overlap(type_dec.span(), error.span()))
            else {
                continue;
            };
            let Some(tag_number) = self.next_tag_number(file.source(), type_dec) else {
                continue;
            };
            let at: Position = self.tag_number_position(file, error.span());
            fixes.push(QuickFix {
                title: format!("Add the tag number `{tag_number}`"),
                edit: TextEdit::new(Range::new(at, at), format!(" = {tag_number}")),
                is_preferred: true,
            });
        }
    }

    /// Gets the position in the `file` where the tag number of the member with the `name` goes.
    ///
    /// # Note
    /// - The tag number goes after the type of the member, or its name.
    /// - So it goes before the `;` or the config block of the member.
    fn tag_number_position(&self, file: &IndexedFile, name: Span) -> Position {
        let end: u32 = Kind::lexer()
            .lex(file.source())
            .iter()
            .filter(|token: &&Token<Kind>| token.span().offset() >= name.end())
            .take_while(|token: &&Token<Kind>| !matches!(token.kind(), Kind::Semi | Kind::LBrace))
            .filter(|token: &&Token<Kind>| {
                !matches!(token.kind(), Kind::Whitespace | Kind::LineComment)
            })
            .last()
            .map_or(name.end(), |token: &Token<Kind>| token.span().end());
        LineIndex::new(file.source()).range(Span::new(end, 0)).start
    }

    /// Gets the next tag number of the `type_dec` in the `source`.
    ///
    /// # Note
    /// - The next tag number is after the highest one that is used or reserved.
    /// - It is `1` without one, & `None` past the highest tag number.
    /// - A struct & a service have no tag numbers.
    fn next_tag_number(&self, source: &str, type_dec: &TypeDecTree) -> Option<u32> {
        if matches!(type_dec, TypeDecTree::Struct(_) | TypeDecTree::Service(_)) {
            return None;
        }
        let used = type_dec
            .members()
            .into_iter()
            .filter_map(|member: &dyn MemberTree| member.tag_number());
        let reserved = type_dec
            .reserved()
            .iter()
            .flat_map(|tree: &ReservedTree| tree.items.iter())
            .flat_map(|item: &ReservedItemTree| match item {
                ReservedItemTree::Tag(tag) => [Some(*tag), None],
                ReservedItemTree::Range { start, end } => [Some(*start), Some(*end)],
                ReservedItemTree::Name(_) => [None, None],
            })
            .flatten();
        let highest: u32 = used
            .chain(reserved)
            .filter_map(|tag: Span| tag.text(source).parse::<u32>().ok())
            .max()
            .unwrap_or(0);
        highest
            .checked_add(1)
            .filter(|next: &u32| *next <= u32::from(u16::MAX))
    }

    /// Gets the qualified name of each type with the `type_name` that another schema file declares.
    ///
    /// The other schema files are those of the project & its dependencies other than the `file`.
    fn declared(&self, file: &IndexedFile, type_name: &str) -> Vec<String> {
        self.index
            .all_files()
            .filter(|other: &&IndexedFile| other.path() != file.path())
            .filter(|other: &&IndexedFile| {
                other.tree().type_decs.iter().any(|type_dec: &TypeDecTree| {
                    type_dec.type_name().text(other.source()) == type_name
                })
            })
            .map(|other: &IndexedFile| other.qualified(type_name))
            .collect()
    }
}

/// Checks if the `name` is a named type, which starts with an uppercase letter.
fn is_named(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase())
}
