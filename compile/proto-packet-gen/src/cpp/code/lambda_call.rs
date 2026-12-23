use crate::cpp::uses;
use code_gen::{Block, CodeBuffer, Statement, WithStatements};

/// A call whose last argument is a lambda that captures by reference.
///
/// (ex: `return read_object(in, [&](std::string_view key) { ... });`)
///
/// # Note
/// - A parameter the body doesn't use has no name, so it isn't an unused parameter.
#[must_use]
pub(crate) struct LambdaCall {
    head: String,
    params: Vec<(String, String)>,
    body: Block,
}

impl LambdaCall {
    //! Construction

    /// Creates a new [LambdaCall] with the `head`, before the lambda. (ex: `return f(in, `)
    pub(crate) fn new<S>(head: S, body: Block) -> Self
    where
        S: Into<String>,
    {
        Self {
            head: head.into(),
            params: Vec::default(),
            body,
        }
    }
}

impl LambdaCall {
    //! Builder

    /// Adds the parameter with the C++ `param_type` and the `name`. Returns the call itself.
    pub(crate) fn with_param<S0, S1>(mut self, param_type: S0, name: S1) -> Self
    where
        S0: Into<String>,
        S1: Into<String>,
    {
        self.params.push((param_type.into(), name.into()));
        self
    }
}

impl Statement for LambdaCall {
    fn write(&self, b: &mut CodeBuffer, level: usize) {
        let body: String = self.body.to_code();
        b.indent(level);
        b.write(self.head.as_str());
        b.write("[&](");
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
        b.write(") {");
        b.end_line();
        self.body.write_statements(b, level + 1);
        b.line(level, "});");
    }
}
