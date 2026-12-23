/// A statement of the body of an inline function.
pub(crate) enum CStatement {
    /// A statement on a line of its own, without its `;`. (ex: `return value`)
    Line(String),

    /// A call with the `head` before its arguments, which go on their own lines when it is long.
    Call(String, Vec<String>),

    /// An `if` of the condition, with the statements of its block, each without its `;`.
    If(String, Vec<String>),
}

/// An inline function of the header that calls the runtime.
pub(crate) struct CInline {
    /// The name.
    pub(crate) name: String,

    /// The C type of the result.
    pub(crate) returns: String,

    /// The parameters.
    pub(crate) params: Vec<String>,

    /// The body.
    pub(crate) body: Vec<CStatement>,
}

impl CInline {
    //! Construction

    /// Creates the function that returns the result of a call of the `runtime` with the `args`.
    pub(crate) fn call(
        name: String,
        returns: &str,
        params: Vec<String>,
        runtime: &str,
        args: Vec<String>,
    ) -> Self {
        let head: String = if returns == "void" {
            format!("{runtime}(")
        } else {
            format!("return {runtime}(")
        };
        Self {
            name,
            returns: returns.to_string(),
            params,
            body: vec![CStatement::Call(head, args)],
        }
    }

    /// Creates the function that reads a view of the C type `view` with a call of the `runtime`.
    ///
    /// # Note
    /// - The runtime gets the address and the size of the view after the `args`.
    pub(crate) fn view(
        name: String,
        view: &str,
        params: Vec<String>,
        runtime: &str,
        args: Vec<String>,
    ) -> Self {
        let mut args: Vec<String> = args;
        args.push("&value".to_string());
        args.push("sizeof value".to_string());
        Self {
            name,
            returns: view.to_string(),
            params,
            body: vec![
                CStatement::Line(format!("{view} value")),
                CStatement::Call(format!("{runtime}("), args),
                CStatement::Line("return value".to_string()),
            ],
        }
    }

    /// Creates the getter of a fixed-size field of a struct ref, which gets its `read` in place.
    ///
    /// # Note
    /// - The getter of an optional field gets the `view` of its option when its `presence` is true.
    /// - A ref with no data gets the `zero` of the field.
    pub(crate) fn struct_field(
        name: String,
        view: &str,
        params: Vec<String>,
        read: String,
        presence: Option<String>,
        zero: &str,
    ) -> Self {
        let body: Vec<CStatement> = match presence {
            Some(presence) => vec![
                CStatement::Line(format!("{view} value = {{false, {zero}}}")),
                CStatement::If(
                    format!("ref.data != NULL && {presence}"),
                    vec![
                        "value.present = true".to_string(),
                        format!("value.value = {read}"),
                    ],
                ),
                CStatement::Line("return value".to_string()),
            ],
            None => vec![
                CStatement::If(
                    "ref.data == NULL".to_string(),
                    vec![format!("return {zero}")],
                ),
                CStatement::Line(format!("return {read}")),
            ],
        };
        Self {
            name,
            returns: view.to_string(),
            params,
            body,
        }
    }

    /// Creates the function that gets the C struct `to` of the `data` and the `len` of the `from`.
    pub(crate) fn convert(name: String, to: &str, from: &str, source: &str) -> Self {
        Self {
            name,
            returns: to.to_string(),
            params: vec![from.to_string()],
            body: vec![
                CStatement::Line(format!("{to} form")),
                CStatement::Line(format!("form.data = {source}data")),
                CStatement::Line(format!("form.len = {source}len")),
                CStatement::Line("return form".to_string()),
            ],
        }
    }
}
