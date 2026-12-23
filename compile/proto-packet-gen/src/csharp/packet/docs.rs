use crate::Docs;
use crate::csharp::CSharpGenerator;
use code_gen::csharp::{WithAttributes, WithComments};

impl CSharpGenerator {
    //! Constants

    /// The C# attribute of a deprecated element.
    const OBSOLETE: &str = "global::System.Obsolete(\"The schema deprecates it.\")";

    /// The C# attribute of a deprecated member of a type of the namespace, as a line before it.
    ///
    /// # Note
    /// - The enum cases and signature declarations of code-gen have no attributes.
    const OBSOLETE_LINE: &str = "[global::System.Obsolete(\"The schema deprecates it.\")]\n    ";
}

impl CSharpGenerator {
    //! Obsolete

    /// Adds the `Obsolete` attribute to the `element` if it `is_deprecated`.
    pub(crate) fn add_obsolete<E>(&self, element: &mut E, is_deprecated: bool)
    where
        E: WithAttributes,
    {
        if is_deprecated {
            element.add_attribute(Self::OBSOLETE);
        }
    }

    /// Adds the `Obsolete` attribute to the `element` if it `is_deprecated`. Returns the element.
    pub(crate) fn with_obsolete<E>(&self, mut element: E, is_deprecated: bool) -> E
    where
        E: WithAttributes,
    {
        self.add_obsolete(&mut element, is_deprecated);
        element
    }

    /// Gets the `Obsolete` attribute line to put before the `text` of a member, if it
    /// `is_deprecated`, with the text.
    ///
    /// # Note
    /// - The member is in a type of the namespace, so it is indented once.
    /// - The `text` is the start of an enum case or of a signature declaration.
    pub(crate) fn obsolete_line(&self, text: &str, is_deprecated: bool) -> String {
        if is_deprecated {
            format!("{}{text}", Self::OBSOLETE_LINE)
        } else {
            text.to_string()
        }
    }
}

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
