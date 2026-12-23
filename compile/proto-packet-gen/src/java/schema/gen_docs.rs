use crate::Docs;
use crate::java::JavaGenerator;
use code_gen::java::{WithAnnotations, WithComments};

impl JavaGenerator {
    //! Docs

    /// Adds the doc comment of a type with the `docs` and the `tags` to the `item`.
    ///
    /// # Note
    /// - The schema text is a block of code after the prose, then the tags. (ex: `@param <C>`)
    /// - The `@deprecated` tag is last.
    pub(crate) fn add_docs<I>(&self, item: &mut I, docs: &Docs, tags: &[String])
    where
        I: WithComments + WithAnnotations,
    {
        self.add_comments(item, docs.comments());
        if let Some(schema) = docs.schema() {
            self.add_schema_docs(item, schema);
        }
        if !tags.is_empty() && !item.comments().is_empty() {
            item.add_comment("");
        }
        for tag in tags {
            item.add_comment(format!(" {tag}"));
        }
        if docs.is_deprecated() {
            self.add_deprecated(item);
        }
    }

    /// Adds the comment `lines` of an element to the doc comment of the `item`.
    ///
    /// # Note
    /// - A comment of the schema is plain text, so its HTML characters are escaped.
    /// - A span in backticks is code.
    pub(crate) fn add_comments<I>(&self, item: &mut I, lines: &[String])
    where
        I: WithComments,
    {
        for line in lines {
            if line.is_empty() {
                item.add_comment("");
            } else {
                item.add_comment(format!(" {}", self.doc_text(line)));
            }
        }
    }

    /// Adds the comment `lines` of an element to the doc comment of the `item`.
    ///
    /// # Note
    /// - The `fallback` is the doc comment of an element without comments.
    pub(crate) fn add_comments_or<I>(&self, item: &mut I, lines: &[String], fallback: &str)
    where
        I: WithComments,
    {
        if lines.is_empty() {
            item.add_comment(format!(" {fallback}"));
        } else {
            self.add_comments(item, lines);
        }
    }

    /// Adds the `@deprecated` tag to the end of the doc comment of the `item`, and the annotation.
    ///
    /// # Note
    /// - A blank line goes before the tag, unless it follows another tag.
    pub(crate) fn add_deprecated<I>(&self, item: &mut I)
    where
        I: WithComments + WithAnnotations,
    {
        let is_after_tag: bool = item
            .comments()
            .last()
            .is_some_and(|line: &String| line.starts_with(" @"));
        if !is_after_tag && !item.comments().is_empty() {
            item.add_comment("");
        }
        item.add_comment(" @deprecated The schema deprecates it.");
        item.add_annotation("Deprecated");
    }

    /// Adds the `schema` declaration of a type to the doc comment of the `item`.
    ///
    /// # Note
    /// - The declaration is in a `pre` block of code, after a blank line if prose is before it.
    /// - It is escaped text instead if as code it would end the comment or break the block.
    fn add_schema_docs<I>(&self, item: &mut I, schema: &str)
    where
        I: WithComments,
    {
        if !item.comments().is_empty() {
            item.add_comment("");
        }
        let schema: String = schema.replace('\t', "    ");
        let is_code: bool = !schema.contains("*/")
            && !schema.contains('@')
            && !schema.contains('\\')
            && self.has_balanced_braces(schema.as_str());
        if is_code {
            item.add_comment(" <pre>{@code");
        } else {
            item.add_comment(" <pre>");
        }
        for line in schema.lines() {
            let line: String = if is_code {
                line.to_string()
            } else {
                self.escape_html(line)
            };
            if line.is_empty() {
                item.add_comment("");
            } else {
                item.add_comment(format!(" {line}"));
            }
        }
        if is_code {
            item.add_comment(" }</pre>");
        } else {
            item.add_comment(" </pre>");
        }
    }

    /// Checks if each `{` of the `text` has a `}` after it, and each `}` a `{` before it.
    fn has_balanced_braces(&self, text: &str) -> bool {
        let mut depth: usize = 0;
        for c in text.chars() {
            match c {
                '{' => depth += 1,
                '}' if depth == 0 => return false,
                '}' => depth -= 1,
                _ => {}
            }
        }
        depth == 0
    }

    /// Gets the doc text of a line of a schema comment.
    ///
    /// # Note
    /// - A span in backticks is code.
    fn doc_text(&self, comment: &str) -> String {
        let mut text: String = String::with_capacity(comment.len());
        for (index, part) in comment.split('`').enumerate() {
            let part: String = self.escape_html(part);
            if index % 2 == 1 && !part.is_empty() {
                text.push_str(format!("<code>{part}</code>").as_str());
            } else {
                text.push_str(part.as_str());
            }
        }
        text
    }

    /// Escapes the characters of the `text` that HTML, a doc comment or a Java file would read.
    pub(crate) fn escape_html(&self, text: &str) -> String {
        let mut escaped: String = String::with_capacity(text.len());
        let mut previous: char = ' ';
        for c in text.chars() {
            match c {
                '&' => escaped.push_str("&amp;"),
                '<' => escaped.push_str("&lt;"),
                '>' => escaped.push_str("&gt;"),
                '@' => escaped.push_str("&#64;"),
                '\\' => escaped.push_str("&#92;"),
                '{' => escaped.push_str("&#123;"),
                '}' => escaped.push_str("&#125;"),
                '/' if previous == '*' => escaped.push_str("&#47;"),
                c => escaped.push(c),
            }
            previous = c;
        }
        escaped
    }
}
