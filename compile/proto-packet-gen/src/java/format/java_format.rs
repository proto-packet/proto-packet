use crate::java::format::{DocBuilder, DocLayout, JavaToken, LineDocs, TokenKind};
use std::collections::BTreeSet;

/// Formats generated Java code as google-java-format does with `--aosp`.
///
/// # Note
/// - The code is written with each statement and declaration on one line.
/// - A line that is too long is split as google-java-format splits it.
/// - An unused import is dropped, and the imports are grouped with `java` and `javax` last.
/// - The annotations with no arguments of a field go on the line of the field.
pub(crate) struct JavaFormat;

impl JavaFormat {
    //! Imports

    /// Gets the lines of the `imports` the `code` uses, in their groups.
    ///
    /// # Note
    /// - The imports of a top-level package are a group, and `java` and `javax` are last.
    pub(crate) fn imports(imports: &[String], code: &str) -> String {
        let used: BTreeSet<String> = Self::used_names(code);
        let mut imports: Vec<&String> = imports
            .iter()
            .filter(|import: &&String| {
                used.contains(import.rsplit('.').next().unwrap_or(import.as_str()))
            })
            .collect();
        imports.sort_by_key(|import: &&String| (Self::import_rank(import), import.as_str()));
        let mut lines: String = String::default();
        let mut last_group: Option<&str> = None;
        for import in imports {
            let group: &str = import.split('.').next().unwrap_or(import.as_str());
            if last_group.is_some_and(|last: &str| last != group) {
                lines.push('\n');
            }
            last_group = Some(group);
            lines.push_str(format!("import {import};\n").as_str());
        }
        lines
    }

    /// Gets the rank of the group of the `import`, with `java` and `javax` after any other.
    fn import_rank(import: &str) -> usize {
        if import.starts_with("java.") {
            1
        } else if import.starts_with("javax.") {
            2
        } else {
            0
        }
    }

    /// Gets the simple names the `code` uses, as code or as references of its docs.
    ///
    /// # Note
    /// - A name after a `.` is a member, so it doesn't use an import.
    /// - The text of a literal or a comment isn't code.
    fn used_names(code: &str) -> BTreeSet<String> {
        let mut names: BTreeSet<String> = BTreeSet::default();
        for line in code.lines() {
            let trimmed: &str = line.trim_start();
            if trimmed.starts_with('*') || trimmed.starts_with("/*") {
                Self::doc_references(trimmed, &mut names);
            } else if let Some(tokens) = JavaToken::lex(Self::without_comment(trimmed)) {
                for (i, token) in tokens.iter().enumerate() {
                    let is_member: bool = i > 0 && tokens[i - 1].is(".");
                    if token.kind == TokenKind::Word && !is_member {
                        Self::add_type_names(&token.text, &mut names);
                    }
                }
            }
        }
        names
    }

    /// Adds the names of the `word` and its type arguments to the `names`.
    fn add_type_names(word: &str, names: &mut BTreeSet<String>) {
        let mut name: String = String::default();
        let mut is_qualified: bool = false;
        for c in word.chars().chain(std::iter::once(' ')) {
            if c.is_alphanumeric() || c == '_' || c == '$' {
                name.push(c);
            } else {
                if !name.is_empty() && !is_qualified {
                    names.insert(std::mem::take(&mut name));
                }
                name.clear();
                is_qualified = c == '.';
            }
        }
    }

    /// Adds the names of the references in the doc `line` to the `names`.
    fn doc_references(line: &str, names: &mut BTreeSet<String>) {
        for tag in [
            "{@link ",
            "{@linkplain ",
            "@see ",
            "@throws ",
            "@exception ",
        ] {
            for (start, _) in line.match_indices(tag) {
                let reference: &str = line[start + tag.len()..].trim_start();
                let name: String = reference
                    .chars()
                    .take_while(|c: &char| c.is_alphanumeric() || *c == '_' || *c == '$')
                    .collect();
                if !name.is_empty() {
                    names.insert(name);
                }
            }
        }
    }

    /// Gets the `line` without its line comment.
    fn without_comment(line: &str) -> &str {
        let mut in_quote: Option<char> = None;
        let mut prev: char = ' ';
        for (i, c) in line.char_indices() {
            match in_quote {
                Some(quote) if c == quote && prev != '\\' => in_quote = None,
                Some(_) => {}
                None if c == '"' || c == '\'' => in_quote = Some(c),
                None if c == '/' && line[i + 1..].starts_with('/') => return &line[..i],
                None => {}
            }
            prev = if prev == '\\' && c == '\\' { ' ' } else { c };
        }
        line
    }
}

impl JavaFormat {
    //! Lines

    /// Formats the lines of the `code`.
    pub(crate) fn lines(code: &str) -> String {
        let lines: Vec<&str> = code.lines().collect();
        let mut formatted: String = String::with_capacity(code.len());
        let mut i: usize = 0;
        while i < lines.len() {
            let (line, used): (String, usize) =
                Self::joined_annotations(&lines[i..]).unwrap_or_else(|| (lines[i].to_string(), 1));
            formatted.push_str(Self::line(&line).as_str());
            formatted.push('\n');
            i += used;
        }
        formatted
    }

    /// Gets the field at the start of the `lines` with its annotations on its line, if it has any.
    ///
    /// # Note
    /// - The annotations must have no arguments, and the line must fit.
    fn joined_annotations(lines: &[&str]) -> Option<(String, usize)> {
        let count: usize = lines
            .iter()
            .take_while(|line: &&&str| Self::is_plain_annotation(line.trim()))
            .count();
        let field: &str = lines.get(count).filter(|_| count > 0)?;
        if !Self::is_field(field.trim()) {
            return None;
        }
        let indent: &str = &field[..field.len() - field.trim_start().len()];
        let mut line: String = indent.to_string();
        for annotation in &lines[..count] {
            line.push_str(annotation.trim());
            line.push(' ');
        }
        line.push_str(field.trim());
        (line.chars().count() <= DocLayout::MAX_WIDTH).then_some((line, count + 1))
    }

    /// Checks if the `line` is an annotation with no arguments.
    fn is_plain_annotation(line: &str) -> bool {
        line.strip_prefix('@').is_some_and(|name: &str| {
            !name.is_empty()
                && name
                    .chars()
                    .all(|c: char| c.is_alphanumeric() || c == '_' || c == '.')
        })
    }

    /// Checks if the `line` declares a field.
    fn is_field(line: &str) -> bool {
        let Some(tokens) = JavaToken::lex(line) else {
            return false;
        };
        let head: usize = tokens
            .iter()
            .position(|t: &JavaToken| t.is("=") || t.is(";"))
            .unwrap_or(0);
        head >= 2
            && tokens.last().is_some_and(|t: &JavaToken| t.is(";"))
            && tokens[..head].iter().all(JavaToken::is_word)
            && !tokens[0].is("return")
    }

    /// Formats the `line`, splitting it when it is too long.
    fn line(line: &str) -> String {
        if line.chars().count() <= DocLayout::MAX_WIDTH {
            return line.to_string();
        }
        let code: &str = line.trim_start();
        let indent: usize = line.len() - code.len();
        let Some(tokens) = JavaToken::lex(code) else {
            return line.to_string();
        };
        match LineDocs::build(code, &tokens) {
            Some(builder) => {
                let builder: DocBuilder = builder;
                let (docs, tags) = builder.finish();
                DocLayout::lay_out(&docs, tags, indent)
            }
            None => line.to_string(),
        }
    }
}
