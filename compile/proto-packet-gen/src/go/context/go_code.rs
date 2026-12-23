use code_gen::CodeBuffer;

/// A writer of Go code, a line at a time, formatted like `gofmt` formats it.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct GoCode {
    buffer: CodeBuffer,
    level: usize,
    temps: usize,
}

impl GoCode {
    //! Construction

    /// Creates a new writer of Go code.
    pub(crate) fn new() -> Self {
        Self {
            buffer: CodeBuffer::new("\t", "\n", 64 * 1024),
            level: 0,
            temps: 0,
        }
    }
}

impl GoCode {
    //! Lines

    /// Writes the `line` at the current level.
    ///
    /// # Note
    /// - A line can hold more lines, each with its tabs from the current level. (ex: a closure)
    pub(crate) fn line(&mut self, line: &str) {
        for part in line.split('\n') {
            let code: &str = part.trim_start_matches('\t');
            self.buffer.line(self.level + part.len() - code.len(), code);
        }
    }

    /// Writes a blank line.
    pub(crate) fn blank(&mut self) {
        self.buffer.end_line();
    }

    /// Writes the `line`, which opens a block, and enters the block.
    pub(crate) fn open(&mut self, line: &str) {
        self.line(line);
        self.level += 1;
    }

    /// Exits a block and closes it.
    pub(crate) fn close(&mut self) {
        self.level -= 1;
        self.line("}");
    }

    /// Exits a block and closes it with the `line`. (ex: `})`)
    pub(crate) fn close_with(&mut self, line: &str) {
        self.level -= 1;
        self.line(line);
    }

    /// Exits the body of a case of a switch, which has no closing line.
    pub(crate) fn end_case(&mut self) {
        self.level -= 1;
    }

    /// Writes the `line`, which closes a block and opens the next. (ex: `} else {`)
    pub(crate) fn reopen(&mut self, line: &str) {
        self.level -= 1;
        self.line(line);
        self.level += 1;
    }

    /// Writes the `lines` of a doc comment.
    pub(crate) fn comments(&mut self, lines: &[String]) {
        for line in lines {
            if line.is_empty() {
                self.line("//");
            } else {
                self.line(format!("// {line}").as_str());
            }
        }
    }

    /// Writes the `schema` text as a code block of a doc comment.
    pub(crate) fn schema_docs(&mut self, schema: &str) {
        for line in schema.lines() {
            if line.is_empty() {
                self.line("//");
            } else {
                self.line(format!("//\t{line}").as_str());
            }
        }
    }

    /// Writes a call of a fn that returns an error, which returns it with the `fail` prefix.
    ///
    /// # Note
    /// - The `fail` prefix is the start of the return statement. (ex: `return false, `)
    pub(crate) fn check(&mut self, call: &str, fail: &str) {
        self.open(format!("if err := {call}; err != nil {{").as_str());
        self.line(format!("{fail}err").as_str());
        self.close();
    }
}

impl GoCode {
    //! Temporary Variables

    /// Gets the number of the next temporary variable of the fn.
    pub(crate) fn temp(&mut self) -> usize {
        self.temps += 1;
        self.temps - 1
    }

    /// Starts a fn, whose temporary variables start from 0.
    pub(crate) fn start_fn(&mut self) {
        self.temps = 0;
    }
}

impl GoCode {
    //! Sub Writers

    /// Creates a writer of code to write into this one later, whose temporary variables follow.
    pub(crate) fn sub(&self) -> Self {
        Self {
            buffer: CodeBuffer::new("\t", "\n", 1024),
            level: 0,
            temps: self.temps,
        }
    }

    /// Checks if the writer has no code.
    pub(crate) fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// Writes the code of the `sub` writer at the current level, and continues its temporary
    /// variables.
    pub(crate) fn join(&mut self, sub: Self) {
        self.temps = sub.temps;
        let code: String = sub.into_code();
        if !code.is_empty() {
            self.line(code.trim_end_matches('\n'));
        }
    }

    /// Gets the code of the `sub` writer, indented a level, to put inside braces in a line.
    pub(crate) fn indented(sub: Self) -> String {
        let code: String = sub.into_code();
        code.trim_end_matches('\n')
            .split('\n')
            .map(|line: &str| format!("\t{line}"))
            .collect::<Vec<String>>()
            .join("\n")
    }
}

impl GoCode {
    //! Export

    /// Gets the code.
    pub(crate) fn into_code(self) -> String {
        self.buffer.into()
    }
}
