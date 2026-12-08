/// A Python expression.
///
/// # Note
/// - An atom is never split, so it is kept short. (ex: `v.x` or `levels - 1`)
#[must_use]
#[derive(Clone, Debug)]
pub(crate) enum PyExpr {
    /// An expression that is never split.
    Atom(String),

    /// A call of a function or a class.
    Call {
        /// The function or the class. (ex: `pps.ListCodec`)
        function: String,

        /// The arguments.
        args: Vec<PyExpr>,

        /// If the call is exploded even when it fits on a line.
        exploded: bool,
    },
}

impl PyExpr {
    //! Construction

    /// Creates the atom of the `code`.
    pub(crate) fn atom<S>(code: S) -> Self
    where
        S: Into<String>,
    {
        Self::Atom(code.into())
    }

    /// Creates the call of the `function` with the `args`.
    pub(crate) fn call<S>(function: S, args: Vec<PyExpr>) -> Self
    where
        S: Into<String>,
    {
        Self::Call {
            function: function.into(),
            args,
            exploded: false,
        }
    }

    /// Creates the call of the `function` with the `args`, exploded when it has any.
    pub(crate) fn exploded_call<S>(function: S, args: Vec<PyExpr>) -> Self
    where
        S: Into<String>,
    {
        Self::Call {
            function: function.into(),
            args,
            exploded: true,
        }
    }
}

impl PyExpr {
    //! Properties

    /// Gets the code of the expression on one line.
    #[must_use]
    pub(crate) fn flat(&self) -> String {
        match self {
            Self::Atom(code) => code.clone(),
            Self::Call { function, args, .. } => {
                let args: Vec<String> = args.iter().map(Self::flat).collect();
                format!("{function}({})", args.join(", "))
            }
        }
    }

    /// Checks if the expression is exploded even when it fits, or holds one that is.
    #[must_use]
    pub(crate) fn is_exploded(&self) -> bool {
        match self {
            Self::Atom(_) => false,
            Self::Call { args, exploded, .. } => {
                (*exploded && !args.is_empty()) || args.iter().any(Self::is_exploded)
            }
        }
    }

    /// Checks if the expression is an atom.
    #[must_use]
    pub(crate) fn is_atom(&self) -> bool {
        matches!(self, Self::Atom(_))
    }
}
