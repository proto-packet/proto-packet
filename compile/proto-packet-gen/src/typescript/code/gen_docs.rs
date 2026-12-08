use crate::Docs;
use crate::typescript::ScriptCode;

impl ScriptCode {
    //! Docs

    /// Writes the doc comment of the `docs`.
    pub(crate) fn docs(&mut self, docs: &Docs) {
        self.doc(Self::doc_lines(docs).as_slice());
    }

    /// Gets the lines of the doc comment of the `docs`.
    ///
    /// # Note
    /// - The schema text of a type is a `pps` code block after the prose.
    /// - A deprecated element has the `@deprecated` tag last, since a tag runs to the next one.
    pub(crate) fn doc_lines(docs: &Docs) -> Vec<String> {
        let mut lines: Vec<String> = docs.comments().to_vec();
        if let Some(schema) = docs.schema() {
            if !lines.is_empty() {
                lines.push(String::default());
            }
            lines.push("```pps".to_string());
            lines.extend(schema.lines().map(|line: &str| line.replace('\t', "    ")));
            lines.push("```".to_string());
        }
        if docs.is_deprecated() {
            if !lines.is_empty() {
                lines.push(String::default());
            }
            lines.push("@deprecated".to_string());
        }
        lines
    }

    /// Writes a doc comment of the `lines`, on one line when there is one line.
    pub(crate) fn doc(&mut self, lines: &[String]) {
        match lines {
            [] => {}
            [line] => self.line(format!("/** {} */", Self::escape(line))),
            lines => {
                self.line("/**");
                for line in lines {
                    if line.is_empty() {
                        self.line(" *");
                    } else {
                        self.line(format!(" * {}", Self::escape(line)));
                    }
                }
                self.line(" */");
            }
        }
    }

    /// Escapes the end of a comment in the `line`.
    fn escape(line: &str) -> String {
        line.replace("*/", "*\\/")
    }
}
