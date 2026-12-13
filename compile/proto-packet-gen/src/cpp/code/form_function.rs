use crate::cpp::FunctionDef;
use code_gen::{Block, WithStatements};

/// A member function of a form, which its class declares & its public header defines.
///
/// # Note
/// - A template function takes the type `S` of a source. (ex: `template <typename S>`)
#[must_use]
pub(crate) struct FormFunction {
    comments: Vec<String>,
    is_deprecated: bool,
    is_static: bool,
    is_template: bool,
    result: String,
    name: String,
    params: Vec<(String, String)>,
    tail: &'static str,
    body: Block,
}

impl FormFunction {
    //! Construction

    /// Creates a new [FormFunction] with the C++ `result` type & the `name`.
    pub(crate) fn new<S0, S1>(result: S0, name: S1) -> Self
    where
        S0: Into<String>,
        S1: Into<String>,
    {
        Self {
            comments: Vec::default(),
            is_deprecated: false,
            is_static: false,
            is_template: false,
            result: result.into(),
            name: name.into(),
            params: Vec::default(),
            tail: "",
            body: Block::default(),
        }
    }
}

impl FormFunction {
    //! Builder

    /// Adds the doc `comment` lines. Returns the function itself.
    pub(crate) fn with_comments<I, S>(mut self, comments: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.comments.extend(comments.into_iter().map(Into::into));
        self
    }

    /// Sets if the function `is_deprecated`. Returns the function itself.
    pub(crate) fn with_deprecated(mut self, is_deprecated: bool) -> Self {
        self.is_deprecated = is_deprecated;
        self
    }

    /// Makes the function static. Returns the function itself.
    pub(crate) fn with_static(mut self) -> Self {
        self.is_static = true;
        self
    }

    /// Makes the function a template of the type `S` of a source. Returns the function itself.
    pub(crate) fn with_template(mut self) -> Self {
        self.is_template = true;
        self
    }

    /// Adds the parameter with the C++ `param_type` & the `name`. Returns the function itself.
    pub(crate) fn with_param<S0, S1>(mut self, param_type: S0, name: S1) -> Self
    where
        S0: Into<String>,
        S1: Into<String>,
    {
        self.params.push((param_type.into(), name.into()));
        self
    }

    /// Sets the `tail`, after the parameters. (ex: ` const noexcept`) Returns the function itself.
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

impl FormFunction {
    //! Code

    /// Gets the declaration in the class.
    ///
    /// # Note
    /// - A deprecated function has the attribute in its declaration, which its definition keeps.
    pub(crate) fn declaration(&self) -> Block {
        let mut block: Block = Block::default();
        for comment in &self.comments {
            block.add_literal(format!("///{comment}"));
        }
        if self.is_template {
            block.add_literal("template <typename S>");
        }
        let params: Vec<String> = self
            .params
            .iter()
            .map(|(param_type, name): &(String, String)| format!("{param_type} {name}"))
            .collect();
        let deprecated: &str = if self.is_deprecated {
            "[[deprecated]] "
        } else {
            ""
        };
        let start: &str = if self.is_static { "static " } else { "" };
        block.with_semi(format!(
            "{deprecated}{start}{} {}({}){}",
            self.result,
            self.name,
            params.join(", "),
            self.tail
        ))
    }

    /// Gets the definition, out of the class with the C++ `class` name.
    ///
    /// # Note
    /// - A function that isn't a template is inline, since it is in a header.
    pub(crate) fn definition(self, class: &str) -> Block {
        let inline: &str = if self.is_template { "" } else { "inline " };
        let mut function: FunctionDef =
            FunctionDef::new(format!("{inline}{} {class}::{}", self.result, self.name));
        for (param_type, name) in self.params {
            function = function.with_param(param_type, name);
        }
        let function: FunctionDef = function.with_tail(self.tail).with_body(self.body);
        let mut block: Block = Block::default();
        if self.is_template {
            block.add_literal("template <typename S>");
        }
        block.with_statement(function)
    }
}
