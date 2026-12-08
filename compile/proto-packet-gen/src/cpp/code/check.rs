use code_gen::{CodeBuffer, Statement};

/// A statement that returns the error of a call that fails.
///
/// (ex: `if (const Error error = f(); error != Error::None) { return error; }`)
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct Check {
    call: String,
}

impl Check {
    //! Construction

    /// Creates a new [Check] of the `call`.
    pub(crate) fn new<S>(call: S) -> Self
    where
        S: Into<String>,
    {
        Self { call: call.into() }
    }
}

impl Statement for Check {
    fn write(&self, b: &mut CodeBuffer, level: usize) {
        b.indent(level);
        b.write("if (const Error error = ");
        b.write(self.call.as_str());
        b.write("; error != Error::None) {");
        b.end_line();
        b.line(level + 1, "return error;");
        b.line(level, "}");
    }
}
