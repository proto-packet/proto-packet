use crate::Docs;
use crate::csharp::CSharpGenerator;
use code_gen::csharp::WithComments;

impl CSharpGenerator {
    //! Docs

    /// Adds the doc comment of the `docs` to the `element`.
    ///
    /// # Note
    /// - The `fallback` is the XML text of the prose of an element without comments.
    /// - The schema text of a type is a `<code>` block after the prose, with a tab as spaces.
    pub(crate) fn add_docs<E>(&self, element: &mut E, docs: &Docs, fallback: Option<&str>)
    where
        E: WithComments,
    {
        match fallback {
            Some(fallback) if docs.comments().is_empty() => {
                element.add_comment(format!(" {fallback}"));
            }
            _ => self.add_doc_lines(element, docs.comments().iter().map(String::as_str)),
        }
        if docs.is_deprecated() {
            element.add_comment(" <para>Deprecated.</para>");
        }
        if let Some(schema) = docs.schema() {
            element.add_comment(" <code>");
            self.add_doc_lines(element, schema.replace('\t', "    ").lines());
            element.add_comment(" </code>");
        }
    }

    /// Adds the `lines` of text to the doc comment of the `element`.
    fn add_doc_lines<'a, E, I>(&self, element: &mut E, lines: I)
    where
        E: WithComments,
        I: Iterator<Item = &'a str>,
    {
        for line in lines {
            if line.is_empty() {
                element.add_comment("");
            } else {
                element.add_comment(format!(" {}", self.xml_text(line)));
            }
        }
    }

    /// Escapes the `text` for a doc comment, which is XML.
    pub(crate) fn xml_text(&self, text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }
}
