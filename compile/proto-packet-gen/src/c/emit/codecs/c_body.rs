use super::CCodecFunction;

/// A statement or a line of a block in the body of a function.
#[derive(Clone, Debug)]
pub(super) struct CBodyLine {
    /// The levels it is in from the body.
    pub(super) level: usize,

    /// The code.
    pub(super) code: String,
}

/// The body of a function of a codec.
#[derive(Clone, Debug, Default)]
pub(super) struct CBody {
    lines: Vec<CBodyLine>,
}

impl CBody {
    //! Construction

    /// Creates the start of a function that reads into a value of the C `name`.
    ///
    /// # Note
    /// - With no value to read into, it reads into a value on the stack.
    pub(super) fn of_read(name: &str) -> Self {
        let mut body: Self = Self::default();
        body.add_line(format!("{name} scratch;"));
        body.add_line(format!("{name} *value = data != NULL ? data : &scratch;"));
        body.add_fail("levels <= 0", "PP_ERROR_NESTED_TOO_DEEP");
        body
    }

    /// Creates the start of a function that measures a value of the C `name`.
    pub(super) fn of_measure(name: &str) -> Self {
        let mut body: Self = Self::of_write(name);
        body.add_fail("levels <= 0", "PP_ERROR_NESTED_TOO_DEEP");
        body
    }

    /// Creates the start of a function that writes a value of the C `name`.
    pub(super) fn of_write(name: &str) -> Self {
        let mut body: Self = Self::default();
        body.add_line(format!("const {name} *value = data;"));
        body
    }
}

impl CBody {
    //! Properties

    /// Gets the lines.
    pub(super) fn lines(&self) -> &[CBodyLine] {
        &self.lines
    }

    /// Checks if a line has the `code` in it.
    pub(super) fn contains(&self, code: &str) -> bool {
        self.lines
            .iter()
            .any(|line: &CBodyLine| line.code.contains(code))
    }
}

impl CBody {
    //! Statements

    /// Adds the line of the `code` at the `level`.
    fn add_line_at<S>(&mut self, level: usize, code: S)
    where
        S: Into<String>,
    {
        self.lines.push(CBodyLine {
            level,
            code: code.into(),
        });
    }

    /// Adds the statement of the `code`.
    pub(super) fn add_line<S>(&mut self, code: S)
    where
        S: Into<String>,
    {
        self.add_line_at(0, code);
    }

    /// Adds the `statements`.
    pub(super) fn add_lines<I>(&mut self, statements: I)
    where
        I: IntoIterator<Item = String>,
    {
        for statement in statements {
            self.add_line(statement);
        }
    }

    /// Adds the lines of the `other` body.
    pub(super) fn append(&mut self, other: Self) {
        self.lines.extend(other.lines);
    }

    /// Adds the `if` of the `condition`, with the `statements` in its block.
    pub(super) fn add_if<S>(&mut self, condition: S, statements: Vec<String>)
    where
        S: AsRef<str>,
    {
        self.add_line(format!("if ({}) {{", condition.as_ref()));
        for statement in statements {
            self.add_line_at(1, statement);
        }
        self.add_line("}");
    }

    /// Adds the return of the `error` when the `condition` is true.
    pub(super) fn add_fail<S>(&mut self, condition: S, error: &str)
    where
        S: AsRef<str>,
    {
        self.add_if(condition, vec![format!("return {error};")]);
    }

    /// Adds the check of an absent field, after the block of its presence.
    ///
    /// # Note
    /// - The `absent` check is a statement, or the head of an `if` whose bytes fail the field.
    pub(super) fn add_absent(&mut self, absent: &str) {
        self.lines.pop();
        match absent.strip_suffix(" {") {
            Some(condition) => {
                self.add_line(format!("}} else {condition} {{"));
                self.add_line_at(1, "return PP_ERROR_INVALID_OPTIONAL;");
            }
            None => {
                self.add_line("} else {");
                self.add_line_at(1, absent);
            }
        }
        self.add_line("}");
    }

    /// Adds the `switch` of the `value`, with its `arms` and its `default`.
    ///
    /// # Note
    /// - The arms with the same statements share them, so no two arms are the same.
    pub(super) fn add_switch(
        &mut self,
        value: &str,
        arms: Vec<(String, Vec<String>)>,
        default: Vec<String>,
    ) {
        let mut groups: Vec<(Vec<String>, Vec<String>)> = Vec::default();
        for (label, lines) in arms {
            match groups
                .iter_mut()
                .find(|(_, group): &&mut (Vec<String>, Vec<String>)| *group == lines)
            {
                Some((labels, _)) => labels.push(label),
                None => groups.push((vec![label], lines)),
            }
        }
        self.add_line(format!("switch ({value}) {{"));
        for (labels, lines) in groups {
            for label in labels {
                self.add_line_at(1, format!("case {label}:"));
            }
            for line in lines {
                self.add_line_at(2, line);
            }
        }
        self.add_line_at(1, "default:");
        for line in default {
            self.add_line_at(2, line);
        }
        self.add_line("}");
    }
}

impl CBody {
    //! Unused Names

    /// Gets the body of the `function`, without its unused variables.
    ///
    /// # Note
    /// - Each parameter it doesn't use has a `(void)` first.
    pub(super) fn into_used(self, function: &CCodecFunction) -> Self {
        let body: Self = self.without_unused();
        let mut used: Self = Self::default();
        for param in function.params {
            let name: &str = param.rsplit([' ', '*']).next().unwrap_or_default();
            if !body.lines.iter().any(|line: &CBodyLine| line.uses(name)) {
                used.add_line(format!("(void){name};"));
            }
        }
        used.append(body);
        used
    }

    /// Gets the body without the declarations of the variables it doesn't use.
    ///
    /// # Note
    /// - A variable is only used by a declaration of another variable that is used.
    fn without_unused(mut self) -> Self {
        let mut index: usize = self.lines.len();
        while index > 0 {
            index -= 1;
            let Some(name) = self.lines[index].declared() else {
                continue;
            };
            let is_used: bool =
                self.lines
                    .iter()
                    .enumerate()
                    .any(|(other, line): (usize, &CBodyLine)| {
                        other != index && line.uses(name.as_str())
                    });
            if !is_used {
                self.lines.remove(index);
                index = self.lines.len();
            }
        }
        self
    }
}

impl CBodyLine {
    //! Names

    /// Gets the name of the variable it declares, if it declares one.
    ///
    /// # Note
    /// - A declaration is a type and a name, like `const T *name`, then a `;` or a ` = `.
    fn declared(&self) -> Option<String> {
        if self.level != 0 || self.code.starts_with("return ") {
            return None;
        }
        let head: &str = match self.code.split_once(" = ") {
            Some((head, _)) => head,
            None => self.code.strip_suffix(';')?,
        };
        let is_declaration: bool = head.contains(' ')
            && head
                .chars()
                .all(|c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | ' ' | '*'));
        if !is_declaration {
            return None;
        }
        head.rsplit([' ', '*']).next().map(str::to_string)
    }

    /// Checks if it uses the C name `name`.
    fn uses(&self, name: &str) -> bool {
        let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
        self.code
            .match_indices(name)
            .any(|(index, _): (usize, &str)| {
                let before: Option<char> = self.code[..index].chars().next_back();
                let after: Option<char> = self.code[index + name.len()..].chars().next();
                !before.is_some_and(is_name) && !after.is_some_and(is_name)
            })
    }
}
