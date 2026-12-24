use crate::python::{PyExpr, PyType};

/// Python code, as lines with their indentation.
///
/// # Note
/// - The code is formatted as `ruff format` formats it, with its default settings.
/// - A statement is on one line when it fits, and is exploded with a trailing comma when it
///   doesn't.
/// - So `ruff format` leaves each statement as it is, even when it would join or split it.
#[must_use]
#[derive(Clone, Debug, Default)]
pub(crate) struct PyCode {
    lines: Vec<PyLine>,
    indent: usize,
}

/// A line of Python code.
#[derive(Clone, Debug)]
struct PyLine {
    /// The text, with its indentation.
    text: String,

    /// If the line is in a docstring.
    is_doc: bool,
}

impl PyCode {
    //! Constants

    /// The most characters of a line.
    pub(crate) const LINE_LENGTH: usize = 88;

    /// The characters of one level of indentation.
    const INDENT: &'static str = "    ";
}

impl PyCode {
    //! Lines

    /// Adds the `line` at the current indentation.
    ///
    /// # Note
    /// - An empty line has no indentation.
    pub(crate) fn line<S>(&mut self, line: S)
    where
        S: AsRef<str>,
    {
        self.push(line.as_ref(), false);
    }

    /// Adds the `line` at the current indentation, as a line of a docstring.
    fn doc_line(&mut self, line: &str) {
        self.push(line, true);
    }

    /// Adds the `line` at the current indentation.
    fn push(&mut self, line: &str, is_doc: bool) {
        let text: String = if line.is_empty() {
            String::default()
        } else {
            format!("{}{line}", Self::INDENT.repeat(self.indent))
        };
        self.lines.push(PyLine { text, is_doc });
    }

    /// Adds an empty line.
    pub(crate) fn blank(&mut self) {
        self.line("");
    }

    /// Indents the next lines one more level.
    pub(crate) fn indent(&mut self) {
        self.indent += 1;
    }

    /// Indents the next lines one less level.
    pub(crate) fn dedent(&mut self) {
        debug_assert!(self.indent > 0);
        self.indent -= 1;
    }

    /// Gets the number of characters of the current indentation.
    #[must_use]
    pub(crate) fn width(&self) -> usize {
        Self::INDENT.len() * self.indent
    }

    /// Checks if the code has no lines.
    #[must_use]
    pub(crate) fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Adds each line of the `code` at the current indentation.
    pub(crate) fn append(&mut self, code: PyCode) {
        for line in code.lines {
            self.push(line.text.as_str(), line.is_doc);
        }
    }
}

impl PyCode {
    //! Docstrings

    /// Adds the docstring of the `lines`.
    ///
    /// # Note
    /// - A docstring of one line ends on that line, and a longer one ends on a line of its own.
    /// - A backslash and three quotes are escaped, and a tab is written as spaces.
    /// - A docstring that ends with a quote has a space before its closing quotes.
    pub(crate) fn docstring(&mut self, lines: &[String]) {
        let lines: Vec<String> = lines
            .iter()
            .map(|line: &String| {
                line.replace('\t', Self::INDENT)
                    .replace('\\', "\\\\")
                    .replace("\"\"\"", "\\\"\\\"\\\"")
                    .trim_end()
                    .to_string()
            })
            .collect();
        match lines.as_slice() {
            [] => {}
            [line] => {
                let space: &str = if line.ends_with('"') { " " } else { "" };
                self.doc_line(format!("\"\"\"{line}{space}\"\"\"").as_str());
            }
            [first, rest @ ..] => {
                self.doc_line(format!("\"\"\"{first}").as_str());
                for line in rest {
                    self.doc_line(line.as_str());
                }
                self.doc_line("\"\"\"");
            }
        }
    }
}

impl PyCode {
    //! Statements

    /// Adds the statement of the `expr`, with the `prefix` before it and the `suffix` after it.
    ///
    /// # Note
    /// - The statement is on one line if it fits, and a call is exploded if it doesn't.
    /// - An exploded call has each argument on its own line, with a trailing comma.
    /// - A call whose function doesn't fit after the `prefix` is in parentheses.
    pub(crate) fn statement(&mut self, prefix: &str, expr: &PyExpr, suffix: &str) {
        let flat: String = format!("{prefix}{}{suffix}", expr.flat());
        if !expr.is_exploded() && self.fits(flat.as_str()) {
            self.line(flat);
            return;
        }
        match expr {
            PyExpr::Call { function, .. }
                if !prefix.is_empty()
                    && suffix.is_empty()
                    && !self.fits(format!("{prefix}{function}(").as_str()) =>
            {
                self.line(format!("{prefix}("));
                self.indent();
                self.statement("", expr, "");
                self.dedent();
                self.line(")");
            }
            PyExpr::Call { function, args, .. } if !args.is_empty() => {
                self.line(format!("{prefix}{function}("));
                self.indent();
                for arg in args {
                    self.statement("", arg, ",");
                }
                self.dedent();
                self.line(format!("){suffix}"));
            }
            _ => self.line(flat),
        }
    }

    /// Adds the assignment of the `value` to the `target`.
    pub(crate) fn assign(&mut self, target: &str, value: &PyExpr) {
        self.statement(format!("{target} = ").as_str(), value, "");
    }

    /// Adds the assignment of the `value` to each of the `targets`, a tuple of them.
    ///
    /// # Note
    /// - The targets are in parentheses with a trailing comma when there is one or they don't fit.
    pub(crate) fn assign_each(&mut self, targets: &[String], value: &PyExpr) {
        let flat: String = match targets {
            [target] => format!("({target},)"),
            _ => targets.join(", "),
        };
        if self.fits(format!("{flat} = {}", value.flat()).as_str()) || value.is_exploded() {
            self.assign(flat.as_str(), value);
            return;
        }
        self.line("(");
        self.indent();
        for target in targets {
            self.line(format!("{target},"));
        }
        self.dedent();
        self.statement(") = ", value, "");
    }

    /// Adds the assignment of the `value` to the `target` if the `condition` is true, and of the
    /// `otherwise` value if it isn't.
    ///
    /// # Note
    /// - It is a conditional expression if it fits on one line, and an `if` statement if it
    ///   doesn't.
    pub(crate) fn assign_if(
        &mut self,
        target: &str,
        value: &PyExpr,
        condition: &str,
        otherwise: &PyExpr,
    ) {
        let flat: String = format!(
            "{target} = {} if {condition} else {}",
            value.flat(),
            otherwise.flat()
        );
        if self.fits(flat.as_str()) && !value.is_exploded() && !otherwise.is_exploded() {
            self.line(flat);
        } else {
            self.line(format!("if {condition}:"));
            self.indent();
            self.assign(target, value);
            self.dedent();
            self.line("else:");
            self.indent();
            self.assign(target, otherwise);
            self.dedent();
        }
    }

    /// Adds the field with the `name` and the `annotation`, of a class, with an optional `value`.
    ///
    /// # Note
    /// - A long annotation is split as `ruff format` splits it. (see [PyType::lines])
    pub(crate) fn annotated(&mut self, name: &str, annotation: &PyType, value: Option<&str>) {
        for line in annotation.lines(self.width(), format!("{name}: ").as_str(), value) {
            self.line(line);
        }
    }

    /// Adds the header of a block with the `args` in parentheses, between the `prefix` and
    /// `suffix`.
    ///
    /// # Note
    /// - The header is on one line if it fits, and has each argument on its own line if it doesn't.
    /// - So a long `def` has a parameter on each line. (ex: `def f(` and `x: int,` and `) -> int:`)
    pub(crate) fn header(&mut self, prefix: &str, args: &[String], suffix: &str) {
        let flat: String = format!("{prefix}({}){suffix}", args.join(", "));
        if self.fits(flat.as_str()) {
            self.line(flat);
            return;
        }
        self.line(format!("{prefix}("));
        self.indent();
        for arg in args {
            self.line(format!("{arg},"));
        }
        self.dedent();
        self.line(format!("){suffix}"));
    }

    /// Adds the header of the method with the `name`, which returns the `returns` type.
    ///
    /// # Note
    /// - The method has `self`, and then a parameter `value` of the `value` type if it has one.
    /// - The `suffix` ends the header. (ex: `:` or `: ...`)
    /// - The header is split as `ruff format` splits it:
    /// - The parameters are on their own line, and then each on its own line with a trailing comma.
    /// - A lone `self` has a trailing comma, and a long return annotation is split after it.
    pub(crate) fn method_header(
        &mut self,
        name: &str,
        value: Option<&PyType>,
        returns: &PyType,
        suffix: &str,
    ) {
        let params: Vec<(&str, &PyType)> = value
            .map(|value: &PyType| ("value", value))
            .into_iter()
            .collect();
        self.method_header_params(name, &params, returns, suffix);
    }

    /// Adds the header of the method with the `name` and the `params`, which returns the `returns`
    /// type.
    ///
    /// # Note
    /// - The method has `self`, and then each of the `params` with its name and its type.
    /// - The header is split like the one of [Self::method_header].
    pub(crate) fn method_header_params(
        &mut self,
        name: &str,
        params: &[(&str, &PyType)],
        returns: &PyType,
        suffix: &str,
    ) {
        let mut flat: Vec<String> = vec!["self".to_string()];
        for (param, param_type) in params {
            flat.push(format!("{param}: {}", param_type.flat()));
        }
        let flat: String = flat.join(", ");
        let returns_flat: String = format!(") -> {}{suffix}", returns.flat());
        if self.fits(format!("def {name}({flat}{returns_flat}").as_str()) {
            self.line(format!("def {name}({flat}{returns_flat}"));
            return;
        }
        self.line(format!("def {name}("));
        self.indent();
        if params.is_empty() {
            self.line("self,");
        } else if !self.fits(flat.as_str()) || !self.fits_outside(&returns_flat) {
            self.line("self,");
            for (param, param_type) in params {
                for line in param_type.param_lines(self.width(), format!("{param}: ").as_str()) {
                    self.line(line);
                }
            }
        } else {
            self.line(flat);
        }
        self.dedent();
        for line in returns.wrapped(self.width(), ") -> ", suffix) {
            self.line(line);
        }
    }

    /// Adds the header of the class with the `name` and the `bases`.
    ///
    /// # Note
    /// - The header is split as `ruff format` splits it:
    /// - The bases are on their own line, and then each on its own line with a trailing comma.
    pub(crate) fn class_header(&mut self, name: &str, bases: &[String]) {
        let flat: String = bases.join(", ");
        if self.fits(format!("class {name}({flat}):").as_str()) {
            self.line(format!("class {name}({flat}):"));
            return;
        }
        self.line(format!("class {name}("));
        self.indent();
        if self.fits(flat.as_str()) {
            self.line(flat);
        } else {
            for base in bases {
                self.line(format!("{base},"));
            }
        }
        self.dedent();
        self.line("):");
    }

    /// Adds the header of an `if` block for any of the `conditions`, and for the `required` one.
    ///
    /// # Note
    /// - The header is split as `ruff format` splits it:
    /// - The conditions are on their own line, and then each on its own line after an `or`.
    pub(crate) fn if_any(&mut self, required: Option<&str>, conditions: &[String]) {
        let any: String = conditions.join(" or ");
        let (start, flat): (String, String) = match required {
            Some(required) => (
                format!("if {required} and ("),
                format!("if {required} and ({any}):"),
            ),
            None => ("if (".to_string(), format!("if {any}:")),
        };
        if self.fits(flat.as_str()) {
            self.line(flat);
            return;
        }
        self.line(start);
        self.indent();
        if self.fits(any.as_str()) {
            self.line(any);
        } else {
            for (index, condition) in conditions.iter().enumerate() {
                let operator: &str = if index == 0 { "" } else { "or " };
                self.line(format!("{operator}{condition}"));
            }
        }
        self.dedent();
        self.line("):");
    }

    /// Checks if the `line` fits one level of indentation out from the current one.
    fn fits_outside(&self, line: &str) -> bool {
        self.width() - Self::INDENT.len() + line.chars().count() <= Self::LINE_LENGTH
    }

    /// Adds the block of the `header`, with the `body` indented under it.
    pub(crate) fn block<F>(&mut self, header: &str, body: F)
    where
        F: FnOnce(&mut Self),
    {
        self.line(header);
        self.indent();
        body(self);
        self.dedent();
    }

    /// Checks if the `line` fits at the current indentation.
    #[must_use]
    pub(crate) fn fits(&self, line: &str) -> bool {
        self.width() + line.chars().count() <= Self::LINE_LENGTH
    }
}

impl PyCode {
    //! Uses

    /// Checks if the code uses the `name` before an attribute. (ex: `uuid` in `uuid.UUID`)
    ///
    /// # Note
    /// - A docstring doesn't use a name.
    #[must_use]
    pub(crate) fn uses(&self, name: &str) -> bool {
        let pattern: String = format!("{name}.");
        self.lines
            .iter()
            .filter(|line: &&PyLine| !line.is_doc)
            .any(|line: &PyLine| {
                line.text
                    .match_indices(pattern.as_str())
                    .any(|(index, _): (usize, &str)| {
                        !line.text[..index]
                            .chars()
                            .next_back()
                            .is_some_and(|c: char| {
                                c.is_ascii_alphanumeric() || c == '_' || c == '.'
                            })
                    })
            })
    }
}

impl PyCode {
    //! Conversions

    /// Converts the code to its text, with a line ending after each line.
    #[must_use]
    pub(crate) fn into_text(self) -> String {
        let mut text: String = String::default();
        for line in self.lines {
            text.push_str(line.text.as_str());
            text.push('\n');
        }
        text
    }
}
