use crate::Docs;
use crate::jvm::JvmFile;
use crate::kotlin::KotlinGenerator;
use code_gen::kotlin::{WithAnnotations, WithComments};
use proto_packet_tree::TypeDec;

impl KotlinGenerator {
    //! Docs

    /// Adds the doc comment of a member with the `docs` to the `item`, and its deprecated
    /// annotation.
    ///
    /// # Note
    /// - The `fallback` is the doc comment of a member without comments.
    pub(crate) fn add_member_docs<I>(
        &self,
        file: &JvmFile<'_>,
        item: &mut I,
        docs: &Docs,
        fallback: &str,
    ) where
        I: WithComments + WithAnnotations,
    {
        self.add_comments_or(item, docs.comments(), fallback);
        if docs.is_deprecated() {
            self.add_deprecated(file, item);
        }
    }

    /// Adds the comment `lines` of an element to the doc comment of the `item`.
    ///
    /// # Note
    /// - A comment of the schema is Markdown text, like KDoc, so a span in backticks is code.
    fn add_comments<I>(&self, item: &mut I, lines: &[String])
    where
        I: WithComments,
    {
        for line in lines {
            if line.is_empty() {
                item.add_comment("");
            } else {
                item.add_comment(format!(" {}", self.escape_comment(line)));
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

    /// Adds the `schema` declaration of a type to the doc comment of the `item`.
    ///
    /// # Note
    /// - The declaration is in a fenced block of code, after a blank line if prose is before it.
    fn add_schema_docs<I>(&self, item: &mut I, schema: &str)
    where
        I: WithComments,
    {
        if !item.comments().is_empty() {
            item.add_comment("");
        }
        item.add_comment(" ```");
        for line in self
            .escape_comment(schema.replace('\t', "    ").as_str())
            .lines()
        {
            if line.is_empty() {
                item.add_comment("");
            } else {
                item.add_comment(format!(" {line}"));
            }
        }
        item.add_comment(" ```");
    }

    /// Escapes the `text` of a doc comment, which Kotlin ends at a `*/` and nests at a `/*`.
    fn escape_comment(&self, text: &str) -> String {
        text.replace("*/", "*&#47;").replace("/*", "&#47;*")
    }
}

impl KotlinGenerator {
    //! Annotations

    /// Adds the `Deprecated` annotation to the `item`.
    pub(crate) fn add_deprecated<I>(&self, file: &JvmFile<'_>, item: &mut I)
    where
        I: WithAnnotations,
    {
        item.add_annotation(format!(
            "{}(\"Deprecated in the schema.\")",
            file.kt("Deprecated")
        ));
    }

    /// Adds the docs and the annotations of the `type_dec` to its `item`.
    ///
    /// # Note
    /// - The `has_deprecated` flag tells if a member of the type is deprecated.
    /// - Kotlin warns of a deprecated element named anywhere, even in its own type.
    /// - So a type whose code names a deprecated element has the warnings suppressed.
    pub(crate) fn add_type_docs<I>(
        &self,
        file: &JvmFile<'_>,
        item: &mut I,
        type_dec: &TypeDec,
        has_deprecated: bool,
    ) where
        I: WithComments + WithAnnotations,
    {
        let docs: Docs = Docs::of_type(type_dec);
        self.add_comments(item, docs.comments());
        if let Some(schema) = docs.schema() {
            self.add_schema_docs(item, schema);
        }
        let is_deprecated: bool = docs.is_deprecated();
        if is_deprecated {
            self.add_deprecated(file, item);
        }
        if is_deprecated || has_deprecated || file.uses_deprecated() {
            item.add_annotation(format!("{}(\"DEPRECATION\")", file.kt("Suppress")));
        }
    }
}
