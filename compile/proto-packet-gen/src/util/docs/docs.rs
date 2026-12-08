use crate::SchemaWriter;
use proto_packet_tree::{TypeDec, WithComments, WithDeprecated};

/// The parts of the doc comment of a type or a member that every language shares.
///
/// # Note
/// - A type's doc is its comments as prose, a deprecated note if it is deprecated, & its schema.
/// - A member's doc is its comments as prose, & a deprecated note if it is deprecated.
/// - Each language writes the parts in its own syntax, with its own form of the deprecated note.
#[must_use]
#[derive(Clone, Debug)]
pub struct Docs {
    comments: Vec<String>,
    is_deprecated: bool,
    schema: Option<String>,
}

impl Docs {
    //! Construction

    /// Creates the docs of the `type_dec`, with its schema text.
    pub fn of_type(type_dec: &TypeDec) -> Self {
        let mut docs: Self = Self::of_member(type_dec);
        docs.schema = Some(SchemaWriter.text_without_comments(type_dec));
        docs
    }

    /// Creates the docs of the `member`.
    pub fn of_member<M>(member: &M) -> Self
    where
        M: WithComments + WithDeprecated,
    {
        Self {
            comments: member
                .comments()
                .iter()
                .map(|comment: &String| Self::comment_line(comment))
                .collect(),
            is_deprecated: member.is_deprecated(),
            schema: None,
        }
    }

    /// Gets the doc line of the `comment`, without the space after its `//` & its trailing space.
    fn comment_line(comment: &str) -> String {
        let line: &str = comment.strip_prefix(' ').unwrap_or(comment);
        line.trim_end().to_string()
    }
}

impl Docs {
    //! Properties

    /// Gets the lines of the comments.
    pub fn comments(&self) -> &[String] {
        self.comments.as_slice()
    }

    /// Checks if the element is deprecated.
    pub const fn is_deprecated(&self) -> bool {
        self.is_deprecated
    }

    /// Gets the schema text of a type, without the comments of the type.
    pub fn schema(&self) -> Option<&str> {
        self.schema.as_deref()
    }
}

impl Docs {
    //! Lines

    /// Gets the lines of the prose: the comments, & the deprecated `note` if it is deprecated.
    ///
    /// # Note
    /// - The `note` is a paragraph, after a blank line when the comments are before it.
    pub fn prose(&self, note: &str) -> Vec<String> {
        let mut lines: Vec<String> = self.comments.clone();
        if self.is_deprecated {
            if !lines.is_empty() {
                lines.push(String::default());
            }
            lines.push(note.to_string());
        }
        lines
    }

    /// Gets the lines of a Markdown doc: the prose with the deprecated `note`, & then the schema.
    ///
    /// # Note
    /// - The schema text of a type is a `pps` code block, after a blank line if prose is before it.
    pub fn markdown_lines(&self, note: &str) -> Vec<String> {
        let mut lines: Vec<String> = self.prose(note);
        if let Some(schema) = self.schema.as_deref() {
            if !lines.is_empty() {
                lines.push(String::default());
            }
            lines.push("```pps".to_string());
            lines.extend(schema.lines().map(str::to_string));
            lines.push("```".to_string());
        }
        lines
    }
}
