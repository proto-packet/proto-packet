use crate::python::PyCode;

/// A Python type, as an annotation.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) enum PyType {
    /// A type with a name. (ex: `int` or `pp.Date`)
    Name(String),

    /// A generic type with its arguments. (ex: `tuple[int, ...]`)
    Subscript {
        /// The name of the generic type.
        name: String,

        /// The arguments.
        args: Vec<PyType>,
    },

    /// A union of types. (ex: `int | None`)
    Union(Vec<PyType>),
}

impl PyType {
    //! Construction

    /// Creates the type with the `name`.
    pub(crate) fn name<S>(name: S) -> Self
    where
        S: Into<String>,
    {
        Self::Name(name.into())
    }

    /// Creates the generic type with the `name` and the `args`.
    pub(crate) fn subscript<S>(name: S, args: Vec<PyType>) -> Self
    where
        S: Into<String>,
    {
        Self::Subscript {
            name: name.into(),
            args,
        }
    }

    /// Creates the union of the type and the `other` type.
    ///
    /// # Note
    /// - A union in either one is flattened. (ex: `A | B | None`)
    pub(crate) fn or(self, other: PyType) -> Self {
        let mut types: Vec<PyType> = match self {
            Self::Union(types) => types,
            single => vec![single],
        };
        match other {
            Self::Union(others) => types.extend(others),
            single => types.push(single),
        }
        Self::Union(types)
    }

    /// Creates the optional type, which is the union of the type and `None`.
    pub(crate) fn optional(self) -> Self {
        self.or(Self::name("None"))
    }
}

impl PyType {
    //! Properties

    /// Gets the code of the type on one line.
    #[must_use]
    pub(crate) fn flat(&self) -> String {
        match self {
            Self::Name(name) => name.clone(),
            Self::Subscript { name, args } => {
                let args: Vec<String> = args.iter().map(Self::flat).collect();
                format!("{name}[{}]", args.join(", "))
            }
            Self::Union(types) => {
                let types: Vec<String> = types.iter().map(Self::flat).collect();
                types.join(" | ")
            }
        }
    }
}

impl PyType {
    //! Lines

    /// Gets the lines of a field of a class with the type as its annotation.
    ///
    /// # Note
    /// - The field is at the `width` of its indentation, and starts with the `prefix`. (`name: `)
    /// - The `value` is after the annotation. (ex: `None`)
    /// - A line is indented from the field's indentation, which the lines don't start with.
    /// - The lines are split as `ruff format` splits them:
    /// - A value that doesn't fit is split at the parentheses of its call, if the line before them
    ///   fits.
    /// - Then it is split into parentheses, if the line before it fits.
    /// - Then a union is split into parentheses, and a generic type at its brackets.
    pub(crate) fn lines(&self, width: usize, prefix: &str, value: Option<&str>) -> Vec<String> {
        let suffix: String = value.map_or(String::default(), |value: &str| format!(" = {value}"));
        let flat: String = format!("{prefix}{}", self.flat());
        if let Some(value) = value
            && !Self::fits(width, 0, format!("{flat}{suffix}").as_str())
        {
            let (function, args): (&str, &str) = value
                .strip_suffix(')')
                .and_then(|call: &str| call.split_once('('))
                .filter(|(_, args): &(&str, &str)| !args.is_empty())
                .unwrap_or(("", value));
            for (function, value) in [(function, args), ("", value)] {
                let first: String = format!("{flat} = {function}(");
                if Self::fits(width, 0, first.as_str()) {
                    return vec![first, format!("    {value}"), ")".to_string()];
                }
            }
        }
        let mut lines: Vec<String> = Vec::default();
        self.add_lines(width, 0, prefix, &suffix, &mut lines);
        lines
    }

    /// Gets the lines of the type between the `prefix` and the `suffix`, at the `width`.
    ///
    /// # Note
    /// - The lines are split as `ruff format` splits a return annotation. (ex: `) -> ` and `:`)
    pub(crate) fn wrapped(&self, width: usize, prefix: &str, suffix: &str) -> Vec<String> {
        let mut lines: Vec<String> = Vec::default();
        self.add_lines(width, 0, prefix, suffix, &mut lines);
        lines
    }

    /// Gets the lines of a parameter of a function with the type, after the `prefix`.
    ///
    /// # Note
    /// - The parameter is at the `width`, and ends with a trailing comma.
    /// - A union that doesn't fit has each of its types on a line, without parentheses.
    pub(crate) fn param_lines(&self, width: usize, prefix: &str) -> Vec<String> {
        let mut lines: Vec<String> = Vec::default();
        match self {
            Self::Union(types)
                if !Self::fits(width, 0, format!("{prefix}{},", self.flat()).as_str()) =>
            {
                for (index, union_type) in types.iter().enumerate() {
                    let prefix: &str = if index == 0 { prefix } else { "| " };
                    let suffix: &str = if index + 1 == types.len() { "," } else { "" };
                    union_type.add_lines(width, 0, prefix, suffix, &mut lines);
                }
            }
            _ => self.add_lines(width, 0, prefix, ",", &mut lines),
        }
        lines
    }

    /// Adds the lines of the type to the `lines`, after the `prefix` and before the `suffix`.
    ///
    /// # Note
    /// - The lines are at the `indent` from the field, which is at the `width`.
    fn add_lines(
        &self,
        width: usize,
        indent: usize,
        prefix: &str,
        suffix: &str,
        lines: &mut Vec<String>,
    ) {
        let pad: String = " ".repeat(indent);
        let flat: String = format!("{prefix}{}{suffix}", self.flat());
        if Self::fits(width, indent, flat.as_str()) {
            lines.push(format!("{pad}{flat}"));
            return;
        }
        match self {
            Self::Name(_) => lines.push(format!("{pad}{flat}")),
            Self::Subscript { name, args } => {
                lines.push(format!("{pad}{prefix}{name}["));
                Self::add_args(args, width, indent + 4, lines);
                lines.push(format!("{pad}]{suffix}"));
            }
            Self::Union(_) => {
                lines.push(format!("{pad}{prefix}("));
                self.add_union(width, indent + 4, "", lines);
                lines.push(format!("{pad}){suffix}"));
            }
        }
    }

    /// Adds the lines of the union, inside parentheses or brackets, with the `suffix` after it.
    ///
    /// # Note
    /// - A union that doesn't fit has each of its types on its own line, after a `| `.
    fn add_union(&self, width: usize, indent: usize, suffix: &str, lines: &mut Vec<String>) {
        let flat: String = format!("{}{suffix}", self.flat());
        let types: &[PyType] = match self {
            Self::Union(types) if !Self::fits(width, indent, flat.as_str()) => types.as_slice(),
            _ => return lines.push(format!("{}{flat}", " ".repeat(indent))),
        };
        for (index, union_type) in types.iter().enumerate() {
            let prefix: &str = if index == 0 { "" } else { "| " };
            let suffix: &str = if index + 1 == types.len() { suffix } else { "" };
            union_type.add_lines(width, indent, prefix, suffix, lines);
        }
    }

    /// Adds the lines of the `args` of a generic type, inside its brackets.
    ///
    /// # Note
    /// - The arguments are on one line if they fit, and each on its own line if they don't.
    /// - Each argument on its own line has a trailing comma, unless it is the only one.
    fn add_args(args: &[PyType], width: usize, indent: usize, lines: &mut Vec<String>) {
        let flat: Vec<String> = args.iter().map(Self::flat).collect();
        let flat: String = flat.join(", ");
        if Self::fits(width, indent, flat.as_str()) {
            return lines.push(format!("{}{flat}", " ".repeat(indent)));
        }
        let suffix: &str = if args.len() == 1 { "" } else { "," };
        for arg in args {
            match arg {
                Self::Union(_) => arg.add_union(width, indent, suffix, lines),
                _ => arg.add_lines(width, indent, "", suffix, lines),
            }
        }
    }

    /// Checks if the `line` fits at the `indent` from a field at the `width`.
    fn fits(width: usize, indent: usize, line: &str) -> bool {
        width + indent + line.chars().count() <= PyCode::LINE_LENGTH
    }
}
