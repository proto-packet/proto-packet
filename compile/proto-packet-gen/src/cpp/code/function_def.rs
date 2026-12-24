use code_gen::{Block, CodeBuffer, Statement, WithStatements};

/// A function definition.
///
/// # Note
/// - A parameter the body doesn't use has no name, so it isn't an unused parameter.
#[must_use]
pub(crate) struct FunctionDef {
    head: String,
    params: Vec<(String, String)>,
    tail: &'static str,
    body: Block,
}

impl FunctionDef {
    //! Construction

    /// Creates a new [FunctionDef] with the `head`, before the parameters.
    ///
    /// (ex: `inline Error Type<::shapes::Point>::measure`)
    pub(crate) fn new<S>(head: S) -> Self
    where
        S: Into<String>,
    {
        Self {
            head: head.into(),
            params: Vec::default(),
            tail: "",
            body: Block::default(),
        }
    }
}

impl FunctionDef {
    //! Builder

    /// Adds the parameter with the C++ `param_type` and the `name`. Returns the function itself.
    pub(crate) fn with_param<S0, S1>(mut self, param_type: S0, name: S1) -> Self
    where
        S0: Into<String>,
        S1: Into<String>,
    {
        self.params.push((param_type.into(), name.into()));
        self
    }

    /// Sets the `tail`, after the parameters. (ex: ` noexcept`) Returns the function itself.
    pub(crate) fn with_tail(mut self, tail: &'static str) -> Self {
        self.tail = tail;
        self
    }

    /// Sets the `body`. Returns the function itself.
    pub(crate) fn with_body(mut self, body: Block) -> Self {
        self.body = body;
        self
    }
}

impl Statement for FunctionDef {
    fn write(&self, b: &mut CodeBuffer, level: usize) {
        let body: String = self.body.to_code();
        b.indent(level);
        b.write(self.head.as_str());
        b.push('(');
        for (index, (param_type, name)) in self.params.iter().enumerate() {
            if index > 0 {
                b.write(", ");
            }
            b.write(param_type.as_str());
            if uses(body.as_str(), name.as_str()) {
                b.push(' ');
                b.write(name.as_str());
            }
        }
        b.push(')');
        b.write(self.tail);
        if self.body.statements().is_empty() {
            b.write(" {}");
            b.end_line();
            return;
        }
        b.write(" {");
        b.end_line();
        self.body.write_statements(b, level + 1);
        b.line(level, "}");
    }
}

/// Checks if the `code` uses the variable with the `name`.
///
/// # Note
/// - A member with the name isn't the variable. (ex: `a.name`, `a->name` or `A::name`)
/// - The text of a string or a char literal isn't code.
pub(crate) fn uses(code: &str, name: &str) -> bool {
    let bytes: &[u8] = code.as_bytes();
    let mut i: usize = 0;
    let mut before: [u8; 2] = *b"  ";
    while i < bytes.len() {
        let c: u8 = bytes[i];
        if c == b'"' || c == b'\'' {
            i = literal_end(bytes, i);
            before = [before[1], c];
        } else if c.is_ascii_alphabetic() || c == b'_' {
            let start: usize = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let is_member: bool = matches!(before, [_, b'.' | b':'] | [b'-', b'>']);
            if !is_member && &code[start..i] == name {
                return true;
            }
            before = *b" a";
        } else {
            if !c.is_ascii_whitespace() {
                before = [before[1], c];
            }
            i += 1;
        }
    }
    false
}

/// Gets the index after the string or the char literal that starts at the `start`.
fn literal_end(bytes: &[u8], start: usize) -> usize {
    let quote: u8 = bytes[start];
    let mut i: usize = start + 1;
    while i < bytes.len() && bytes[i] != quote {
        i += if bytes[i] == b'\\' { 2 } else { 1 };
    }
    i + 1
}
