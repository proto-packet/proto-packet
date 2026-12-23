use crate::cpp::FunctionDef;
use code_gen::{Block, WithStatements};

/// A member function of a form, which its class declares and its public header defines.
///
/// # Note
/// - A template function takes the types of its sources. (ex: `template <typename S>`)
#[must_use]
pub(crate) struct FormFunction {
    comments: Vec<String>,
    is_deprecated: bool,
    is_static: bool,
    templates: Vec<&'static str>,
    result: String,
    name: String,
    params: Vec<(String, String)>,
    tail: &'static str,
    body: Block,
}

impl FormFunction {
    //! Construction

    /// Creates a new [FormFunction] with the C++ `result` type and the `name`.
    pub(crate) fn new<S0, S1>(result: S0, name: S1) -> Self
    where
        S0: Into<String>,
        S1: Into<String>,
    {
        Self {
            comments: Vec::default(),
            is_deprecated: false,
            is_static: false,
            templates: Vec::default(),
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
    pub(crate) fn with_template(self) -> Self {
        self.with_template_type("S")
    }

    /// Adds the type `name` to the parameters of the template. Returns the function itself.
    pub(crate) fn with_template_type(mut self, name: &'static str) -> Self {
        self.templates.push(name);
        self
    }

    /// Adds the parameter with the C++ `param_type` and the `name`. Returns the function itself.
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

    /// Gets the line that starts a template, if the function is one. (ex: `template <typename S>`)
    fn template_line(&self) -> Option<String> {
        if self.templates.is_empty() {
            return None;
        }
        let types: Vec<String> = self
            .templates
            .iter()
            .map(|name: &&str| format!("typename {name}"))
            .collect();
        Some(format!("template <{}>", types.join(", ")))
    }

    /// Gets the declaration in the class.
    ///
    /// # Note
    /// - A deprecated function has the attribute in its declaration, which its definition keeps.
    pub(crate) fn declaration(&self) -> Block {
        let mut block: Block = Block::default();
        for comment in &self.comments {
            block.add_literal(format!("///{comment}"));
        }
        if let Some(line) = self.template_line() {
            block.add_literal(line);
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
        let line: Option<String> = self.template_line();
        let inline: &str = if line.is_some() { "" } else { "inline " };
        let mut function: FunctionDef =
            FunctionDef::new(format!("{inline}{} {class}::{}", self.result, self.name));
        for (param_type, name) in self.params {
            function = function.with_param(param_type, name);
        }
        let function: FunctionDef = function.with_tail(self.tail).with_body(self.body);
        let mut block: Block = Block::default();
        if let Some(line) = line {
            block.add_literal(line);
        }
        block.with_statement(function)
    }
}
