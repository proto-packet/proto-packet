use crate::Docs;
use crate::c::CGenerator;

impl CGenerator {
    //! Constants

    /// The most characters of a line, which the `.clang-format` of the runtime has too.
    pub(crate) const LINE_LEN: usize = 100;

    /// The indent of a level.
    pub(crate) const INDENT: &'static str = "    ";
}

impl CGenerator {
    //! Text
    //!
    //! The code is written as `clang-format` formats it, so formatting leaves it as it is.

    /// Writes the `head`, the `items` and the `tail`, on one line when it fits.
    ///
    /// # Note
    /// - Otherwise each item is on a line of its own, a level in, and the `tail` is on its own
    ///   line.
    /// - The last item of a broken `is_braced` list has a comma, which keeps it broken.
    pub(crate) fn write_list(
        &self,
        code: &mut String,
        level: usize,
        head: &str,
        items: &[String],
        tail: &str,
        is_braced: bool,
    ) {
        let indent: String = Self::INDENT.repeat(level);
        let line: String = format!("{indent}{head}{}{tail}", items.join(", "));
        if items.is_empty() || line.chars().count() <= Self::LINE_LEN {
            code.push_str(&line);
            code.push('\n');
            return;
        }
        let item_indent: String = self.write_list_head(code, &indent, head);
        for (index, item) in items.iter().enumerate() {
            let comma: &str = if is_braced || index + 1 < items.len() {
                ","
            } else {
                ""
            };
            code.push_str(&format!("{item_indent}{}{item}{comma}\n", Self::INDENT));
        }
        code.push_str(&format!("{indent}{tail}\n"));
    }

    /// Writes the `head` of a broken list, and gets the indent the items are a level in from.
    ///
    /// # Note
    /// - A long head of a variable is broken before the name, which goes a level in with the items.
    fn write_list_head(&self, code: &mut String, indent: &str, head: &str) -> String {
        let declaration: Option<(&str, &str)> = head
            .strip_suffix(" = {")
            .and_then(|declaration: &str| declaration.rsplit_once(' '));
        match declaration {
            Some((start, name)) if indent.len() + head.len() > Self::LINE_LEN => {
                code.push_str(&format!("{indent}{start}\n"));
                let indent: String = format!("{indent}{}", Self::INDENT);
                code.push_str(&format!("{indent}{name} = {{\n"));
                indent
            }
            _ => {
                code.push_str(&format!("{indent}{head}\n"));
                indent.to_string()
            }
        }
    }

    /// Writes the `declaration` and its `end`, breaking it before its last word when it is long.
    ///
    /// # Note
    /// - The last word is the declarator, which goes a level in on the next line.
    pub(crate) fn write_declaration(
        &self,
        code: &mut String,
        level: usize,
        declaration: &str,
        end: &str,
    ) {
        let indent: String = Self::INDENT.repeat(level);
        let line: String = format!("{indent}{declaration}{end}");
        match declaration.rsplit_once(' ') {
            Some((head, last)) if line.chars().count() > Self::LINE_LEN => {
                code.push_str(&format!(
                    "{indent}{head}\n{indent}{}{last}{end}\n",
                    Self::INDENT
                ));
            }
            _ => {
                code.push_str(&line);
                code.push('\n');
            }
        }
    }

    /// Writes the `statement`, breaking the call in it as `clang-format` does when it is long.
    ///
    /// # Note
    /// - A call in `PP_TRY` goes on a line of its own when it fits, and else has an argument a
    ///   line.
    /// - Any other call has an argument a line.
    pub(crate) fn write_statement(&self, code: &mut String, level: usize, statement: &str) {
        let indent: String = Self::INDENT.repeat(level);
        if indent.len() + statement.chars().count() > Self::LINE_LEN {
            if let Some(call) = statement
                .strip_prefix("PP_TRY(")
                .and_then(|call: &str| call.strip_suffix(");"))
            {
                if indent.len() + Self::INDENT.len() + call.chars().count() <= Self::LINE_LEN {
                    let inner: String = format!("{indent}{}{call}", Self::INDENT);
                    code.push_str(&format!("{indent}PP_TRY(\n{inner}\n{indent});\n"));
                    return;
                }
                if let Some((head, args)) = Self::split_call(call) {
                    let head: String = format!("PP_TRY({head}(");
                    self.write_list(code, level, head.as_str(), &args, "));", false);
                    return;
                }
            }
            if let Some((head, args)) = statement.strip_suffix(';').and_then(Self::split_call) {
                self.write_list(code, level, format!("{head}(").as_str(), &args, ");", false);
                return;
            }
        }
        code.push_str(&format!("{indent}{statement}\n"));
    }

    /// Splits the `call`, which ends with its `)`, into the text before its `(` and its arguments.
    fn split_call(call: &str) -> Option<(&str, Vec<String>)> {
        let (head, rest): (&str, &str) = call.strip_suffix(')')?.split_once('(')?;
        let mut args: Vec<String> = Vec::default();
        let mut depth: usize = 0;
        let mut start: usize = 0;
        for (index, c) in rest.char_indices() {
            match c {
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => {
                    args.push(rest[start..index].trim().to_string());
                    start = index + 1;
                }
                _ => {}
            }
        }
        args.push(rest[start..].trim().to_string());
        Some((head, args))
    }

    /// Writes the doc comment of the `lines`.
    ///
    /// # Note
    /// - A comment of one line is on one line.
    /// - The text can't end the comment or start another, so `*/` and `/*` get a space.
    pub(crate) fn write_doc(&self, code: &mut String, level: usize, lines: &[String]) {
        let indent: String = Self::INDENT.repeat(level);
        let lines: Vec<String> = lines
            .iter()
            .map(|line: &String| line.replace("*/", "* /").replace("/*", "/ *"))
            .collect();
        match lines.as_slice() {
            [] => {}
            [line] => code.push_str(&format!("{indent}/** {line} */\n")),
            lines => {
                code.push_str(&format!("{indent}/**\n"));
                for line in lines {
                    if line.is_empty() {
                        code.push_str(&format!("{indent} *\n"));
                    } else {
                        code.push_str(&format!("{indent} * {line}\n"));
                    }
                }
                code.push_str(&format!("{indent} */\n"));
            }
        }
    }

    /// Gets the lines of the doc comment of the `docs`.
    pub(crate) fn doc_lines(&self, docs: &Docs) -> Vec<String> {
        docs.markdown_lines("@deprecated")
    }

    /// Gets the C string literal of the ASCII `text`.
    pub(crate) fn string_literal(&self, text: &str) -> String {
        format!("\"{text}\"")
    }
}
