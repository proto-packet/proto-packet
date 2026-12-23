use std::collections::BTreeSet;

/// The simple names some generated code uses, as code or as references of its docs.
///
/// # Note
/// - A name after a `.` is a member, so it doesn't use an import.
/// - The text of a literal or a comment isn't code.
pub(crate) struct UsedNames {
    names: BTreeSet<String>,
}

impl UsedNames {
    //! Construction

    /// Creates the [UsedNames] of the `code`.
    ///
    /// # Note
    /// - A reference in a doc comment starts with one of the `doc_references`.
    pub(crate) fn new(code: &str, doc_references: &[&str]) -> Self {
        let mut names: Self = Self {
            names: BTreeSet::default(),
        };
        for line in code.lines() {
            let line: &str = line.trim_start();
            if line.starts_with('*') || line.starts_with("/*") {
                names.add_doc_line(line, doc_references);
            } else {
                names.add_line(line);
            }
        }
        names
    }

    /// Adds the names of the `line` of code.
    fn add_line(&mut self, line: &str) {
        let mut rest: &str = line;
        let mut is_member: bool = false;
        while let Some(c) = rest.chars().next() {
            let len: usize = match c {
                '"' | '\'' => Self::quoted_len(rest, c),
                '/' if rest.starts_with("//") => return,
                c if Self::is_name_char(c) => {
                    let name: &str = Self::name_at(rest);
                    if !is_member && !c.is_ascii_digit() {
                        self.names.insert(name.to_string());
                    }
                    name.len()
                }
                c => c.len_utf8(),
            };
            is_member = c == '.' && !rest.starts_with("..");
            rest = &rest[len..];
        }
    }

    /// Adds the names of the references in the `line` of a doc comment.
    fn add_doc_line(&mut self, line: &str, doc_references: &[&str]) {
        for start in doc_references {
            for (index, _) in line.match_indices(start) {
                let name: &str = Self::name_at(line[index + start.len()..].trim_start());
                if !name.is_empty() {
                    self.names.insert(name.to_string());
                }
            }
        }
    }

    /// Checks if a name has the character `c`.
    fn is_name_char(c: char) -> bool {
        c.is_alphanumeric() || c == '_' || c == '$'
    }

    /// Gets the name at the start of the `text`, which is empty if there is none.
    fn name_at(text: &str) -> &str {
        let end: usize = text
            .find(|c: char| !Self::is_name_char(c))
            .unwrap_or(text.len());
        &text[..end]
    }

    /// Gets the length of the literal at the start of the `text`, with both of its `quote`s.
    fn quoted_len(text: &str, quote: char) -> usize {
        let mut is_escaped: bool = false;
        for (index, c) in text.char_indices().skip(1) {
            if c == quote && !is_escaped {
                return index + 1;
            }
            is_escaped = c == '\\' && !is_escaped;
        }
        text.len()
    }
}

impl UsedNames {
    //! Properties

    /// Checks if the code uses the `name`.
    pub(crate) fn contains(&self, name: &str) -> bool {
        self.names.contains(name)
    }
}
