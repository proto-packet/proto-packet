use crate::typescript::{FileContext, ScriptCode, ScriptExpr};

impl FileContext<'_> {
    //! Members

    /// Writes the `line` of a member at the `index`, after its doc comment of the `doc` lines.
    pub(crate) fn gen_member(code: &mut ScriptCode, index: usize, doc: &[String], line: &str) {
        Self::gen_member_doc(code, index, doc);
        code.line(line);
    }

    /// Writes the doc comment of the `doc` lines of a member at the `index`.
    ///
    /// # Note
    /// - A member with a doc comment has a blank line before it, unless it is first.
    pub(crate) fn gen_member_doc(code: &mut ScriptCode, index: usize, doc: &[String]) {
        if index > 0 && !doc.is_empty() {
            code.blank();
        }
        code.doc(doc);
    }

    /// Gets the JSON text of a field with the `field_name`, of the `value` with the `codec`.
    ///
    /// # Note
    /// - The text starts with a comma. (ex: `,"x":1`)
    pub(crate) fn field_json(field_name: &str, codec: &str, value: &str) -> ScriptExpr {
        ScriptExpr::Concat(vec![
            ScriptExpr::text(format!("',\"{field_name}\":'")),
            ScriptExpr::call(format!("{codec}.toJson"), &[value]),
        ])
    }

    /// Gets the offset of `start` by the `offset`. (ex: `start + 4`)
    pub(crate) fn offset(start: &str, offset: usize) -> String {
        if offset == 0 {
            start.to_string()
        } else {
            format!("{start} + {offset}")
        }
    }

    /// Gets the name of a parameter that is `used`, or that starts with `_` when it isn't.
    pub(crate) fn param(name: &str, is_used: bool) -> String {
        if is_used {
            name.to_string()
        } else {
            format!("_{name}")
        }
    }

    /// Gets the type annotation `annotation` in TypeScript, or nothing in JavaScript.
    pub(crate) fn annotation(&self, annotation: &str) -> String {
        if self.generator().dialect().is_typed() {
            annotation.to_string()
        } else {
            String::default()
        }
    }
}
