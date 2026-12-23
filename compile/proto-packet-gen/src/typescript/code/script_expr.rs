use crate::typescript::ScriptCode;

/// The width under which the key of a property is never followed by a line break, like Prettier.
const SHORT_KEY_WIDTH: usize = 5;

/// An expression of the generated code, which is broken over lines like Prettier when too long.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) enum ScriptExpr {
    /// Text that is never broken. (ex: `value.x`)
    Text(String),

    /// A call of the callee with the arguments, which go on their own lines when broken.
    Call(String, Vec<ScriptExpr>),

    /// A chain of `+`, whose operands go on their own lines when broken.
    Concat(Vec<ScriptExpr>),

    /// A conditional of a test, its value when true and its value when false.
    ///
    /// # Note
    /// - A binary test is broken after the operator of an assignment, like Prettier does.
    Conditional(Box<ScriptExpr>, Box<ScriptExpr>, Box<ScriptExpr>),
}

impl ScriptExpr {
    //! Construction

    /// Creates the text `text`.
    pub(crate) fn text<S>(text: S) -> Self
    where
        S: Into<String>,
    {
        Self::Text(text.into())
    }

    /// Creates a call of the `callee` with the text `args`.
    pub(crate) fn call<S>(callee: S, args: &[&str]) -> Self
    where
        S: Into<String>,
    {
        Self::Call(
            callee.into(),
            args.iter().map(|arg: &&str| Self::text(*arg)).collect(),
        )
    }

    /// Creates the conditional `test ? then : otherwise`.
    pub(crate) fn conditional(test: Self, then: Self, otherwise: Self) -> Self {
        Self::Conditional(Box::new(test), Box::new(then), Box::new(otherwise))
    }
}

impl ScriptExpr {
    //! Properties

    /// Gets the text of the expression on one line.
    pub(crate) fn flat(&self) -> String {
        match self {
            Self::Text(text) => text.clone(),
            Self::Call(callee, args) => {
                let args: Vec<String> = args.iter().map(Self::flat).collect();
                format!("{callee}({})", args.join(", "))
            }
            Self::Concat(parts) => {
                let parts: Vec<String> = parts.iter().map(Self::flat).collect();
                parts.join(" + ")
            }
            Self::Conditional(test, then, otherwise) => {
                format!("{} ? {} : {}", test.flat(), then.flat(), otherwise.flat())
            }
        }
    }

    /// Checks if the expression is broken even when it fits, like Prettier does.
    ///
    /// # Note
    /// - A call with more than one function in its arguments has each argument on its own line.
    fn must_break(&self) -> bool {
        match self {
            Self::Call(_, args) => {
                let functions: usize = args
                    .iter()
                    .filter(
                        |arg: &&Self| matches!(arg, Self::Text(text) if text.starts_with("() =>")),
                    )
                    .count();
                functions > 1
            }
            _ => false,
        }
    }

    /// Checks if the expression is broken after the operator of an assignment, when too long.
    ///
    /// # Note
    /// - A call is broken after the operator only when its callee doesn't fit after it.
    fn is_broken_after_operator(&self, code: &ScriptCode, target: &str) -> bool {
        match self {
            Self::Text(_) | Self::Concat(_) => true,
            Self::Call(callee, _) => !code.fits(format!("{target}{callee}(").as_str()),
            Self::Conditional(test, _, _) => test.flat().contains(" === "),
        }
    }
}

impl ScriptCode {
    //! Expressions

    /// Writes the `expr` after the `prefix` and before the `suffix`, broken when it doesn't fit.
    ///
    /// # Note
    /// - A call has each argument on its own line with a comma.
    /// - A chain of `+` has each operand on its own line, in parentheses after a `return`.
    /// - A conditional has its test after the `prefix`, and its values a level in.
    pub(crate) fn expr(&mut self, prefix: &str, expr: &ScriptExpr, suffix: &str) {
        let line: String = format!("{prefix}{}{suffix}", expr.flat());
        if !expr.must_break() && self.fits(line.as_str()) {
            self.line(line);
            return;
        }
        match expr {
            ScriptExpr::Text(_) => self.line(line),
            ScriptExpr::Call(callee, args) => {
                self.open(format!("{prefix}{callee}("));
                for arg in args {
                    self.expr("", arg, ",");
                }
                self.close(format!("){suffix}"));
            }
            ScriptExpr::Concat(parts) if prefix.is_empty() => self.operands(parts, suffix),
            ScriptExpr::Concat(parts) => {
                self.open(format!("{prefix}("));
                self.operands(parts, "");
                self.close(format!("){suffix}"));
            }
            ScriptExpr::Conditional(test, then, otherwise) => {
                self.expr(prefix, test, "");
                self.level_in();
                self.branch("? ", then, "");
                self.branch(": ", otherwise, suffix);
                self.outdent();
            }
        }
    }

    /// Writes a value of a conditional after its `prefix` (`? ` or `: `), and before the `suffix`.
    ///
    /// # Note
    /// - A broken value is aligned after the `prefix`, like Prettier does.
    fn branch(&mut self, prefix: &str, expr: &ScriptExpr, suffix: &str) {
        let line: String = format!("{prefix}{}{suffix}", expr.flat());
        match expr {
            ScriptExpr::Call(callee, args) if expr.must_break() || !self.fits(line.as_str()) => {
                self.line(format!("{prefix}{callee}("));
                self.level_in();
                self.level_in();
                for arg in args {
                    self.expr("", arg, ",");
                }
                self.outdent();
                self.line(format!("){suffix}"));
                self.outdent();
            }
            _ => self.expr(prefix, expr, suffix),
        }
    }

    /// Writes the assignment of the `expr` to the `target`, before the `suffix`.
    ///
    /// # Note
    /// - The `target` ends with its operator. (ex: `value.x = ` or `x: `)
    /// - An expression that doesn't fit goes on the next line, a level in, like Prettier does.
    pub(crate) fn assign(&mut self, target: &str, expr: &ScriptExpr, suffix: &str) {
        let line: String = format!("{target}{}{suffix}", expr.flat());
        if !expr.must_break() && self.fits(line.as_str()) {
            self.line(line);
        } else if expr.is_broken_after_operator(self, target) {
            self.line(target.trim_end());
            self.level_in();
            self.expr("", expr, suffix);
            self.outdent();
        } else {
            self.expr(target, expr, suffix);
        }
    }

    /// Writes the object of the `properties` after the `prefix` and before the `suffix`.
    ///
    /// # Note
    /// - The object is on one line when it fits, and else each property is on its own line.
    /// - A value is broken after the key of its property only when the key isn't short.
    pub(crate) fn object_expr(
        &mut self,
        prefix: &str,
        properties: &[(String, ScriptExpr)],
        suffix: &str,
    ) {
        let flat: Vec<String> = properties
            .iter()
            .map(|(key, value): &(String, ScriptExpr)| format!("{key}: {}", value.flat()))
            .collect();
        let line: String = match flat.is_empty() {
            true => format!("{prefix}{{}}{suffix}"),
            false => format!("{prefix}{{ {} }}{suffix}", flat.join(", ")),
        };
        if self.fits(line.as_str()) {
            self.line(line);
            return;
        }
        self.open(format!("{prefix}{{"));
        for (key, value) in properties {
            let target: String = format!("{key}: ");
            if key.chars().count() < SHORT_KEY_WIDTH {
                self.expr(target.as_str(), value, ",");
            } else {
                self.assign(target.as_str(), value, ",");
            }
        }
        self.close(format!("}}{suffix}"));
    }

    /// Writes the `statement` when the `condition` is true, on the next line when it doesn't fit.
    pub(crate) fn if_statement(&mut self, condition: &str, statement: &str) {
        let line: String = format!("if ({condition}) {statement}");
        if self.fits(line.as_str()) {
            self.line(line);
        } else {
            self.line(format!("if ({condition})"));
            self.level_in();
            self.line(statement);
            self.outdent();
        }
    }

    /// Opens the block of an `if` with the `condition`, which is on its own line when too long.
    pub(crate) fn open_if(&mut self, condition: &str) {
        let line: String = format!("if ({condition}) {{");
        if self.fits(line.as_str()) {
            self.open(line);
        } else {
            self.open("if (");
            self.line(condition);
            self.reopen(") {");
        }
    }

    /// Writes the `operands` of a chain of `+` on their own lines, and the `suffix` after the last.
    fn operands(&mut self, operands: &[ScriptExpr], suffix: &str) {
        let last: usize = operands.len().saturating_sub(1);
        for (index, operand) in operands.iter().enumerate() {
            let operand_suffix: &str = if index == last { suffix } else { " +" };
            self.expr("", operand, operand_suffix);
        }
    }
}
