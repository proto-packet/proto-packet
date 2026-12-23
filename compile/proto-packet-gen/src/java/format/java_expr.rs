/// A Java expression, as the formatter of long lines reads it.
#[derive(Clone, Debug)]
pub(crate) enum JavaExpr {
    /// A name, a keyword or a literal. (ex: `value`, `this` or `"text"`)
    Name(String),

    /// An expression in parentheses.
    Paren(Box<JavaExpr>),

    /// A cast to the type.
    Cast(String, Box<JavaExpr>),

    /// A prefix operator and its operand. (ex: `!done`)
    Prefix(String, Box<JavaExpr>),

    /// An operand and its postfix operator. (ex: `i++`)
    Postfix(Box<JavaExpr>, String),

    /// A binary operator and its operands.
    Binary(Box<JavaExpr>, String, Box<JavaExpr>),

    /// An `instanceof` test of the type, with its binding. (ex: `Point that`)
    InstanceOf(Box<JavaExpr>, String),

    /// A `?:` expression.
    Conditional(Box<JavaExpr>, Box<JavaExpr>, Box<JavaExpr>),

    /// An assignment with the operator.
    Assign(Box<JavaExpr>, String, Box<JavaExpr>),

    /// A field of the expression.
    Select(Box<JavaExpr>, String),

    /// A call of the method with the name on the receiver, with the arguments.
    Call(Option<Box<JavaExpr>>, String, Vec<JavaExpr>),

    /// An element of the array.
    Index(Box<JavaExpr>, Box<JavaExpr>),

    /// A method reference. (ex: `Point::decode`)
    Reference(Box<JavaExpr>, String),

    /// A new object of the class with the arguments.
    NewClass(String, Vec<JavaExpr>),

    /// A new array of the type, with its dimensions or its elements.
    NewArray(String, Vec<JavaExpr>, Option<Vec<JavaExpr>>),

    /// The elements of an array. (ex: `{1, 2}`)
    ArrayInit(Vec<JavaExpr>),

    /// A lambda with the parameters and the body.
    Lambda(String, Box<JavaExpr>),
}

impl JavaExpr {
    //! Properties

    /// Gets the code of the expression on one line.
    pub(crate) fn flat(&self) -> String {
        match self {
            Self::Name(name) => name.clone(),
            Self::Paren(e) => format!("({})", e.flat()),
            Self::Cast(t, e) => format!("({t}) {}", e.flat()),
            Self::Prefix(op, e) => format!("{op}{}", e.flat()),
            Self::Postfix(e, op) => format!("{}{op}", e.flat()),
            Self::Binary(a, op, b) => format!("{} {op} {}", a.flat(), b.flat()),
            Self::InstanceOf(e, t) => format!("{} instanceof {t}", e.flat()),
            Self::Conditional(c, a, b) => format!("{} ? {} : {}", c.flat(), a.flat(), b.flat()),
            Self::Assign(a, op, b) => format!("{} {op} {}", a.flat(), b.flat()),
            Self::Select(e, name) => format!("{}.{name}", e.flat()),
            Self::Call(None, name, args) => format!("{name}({})", Self::flat_list(args)),
            Self::Call(Some(e), name, args) => {
                format!("{}.{name}({})", e.flat(), Self::flat_list(args))
            }
            Self::Index(e, i) => format!("{}[{}]", e.flat(), i.flat()),
            Self::Reference(e, name) => format!("{}::{name}", e.flat()),
            Self::NewClass(t, args) => format!("new {t}({})", Self::flat_list(args)),
            Self::NewArray(t, dims, init) => Self::flat_new_array(t, dims, init.as_deref()),
            Self::ArrayInit(elements) => format!("{{{}}}", Self::flat_list(elements)),
            Self::Lambda(params, body) => format!("{params} -> {}", body.flat()),
        }
    }

    /// Gets the code of the `list` on one line.
    fn flat_list(list: &[JavaExpr]) -> String {
        let list: Vec<String> = list.iter().map(JavaExpr::flat).collect();
        list.join(", ")
    }

    /// Gets the code of a new array on one line.
    fn flat_new_array(t: &str, dims: &[JavaExpr], init: Option<&[JavaExpr]>) -> String {
        let mut code: String = format!("new {t}");
        for dim in dims {
            code.push_str(format!("[{}]", dim.flat()).as_str());
        }
        if let Some(init) = init {
            code.push_str(format!(" {{{}}}", Self::flat_list(init)).as_str());
        }
        code
    }

    /// Gets the width of the expression on one line.
    pub(crate) fn width(&self) -> usize {
        self.flat().chars().count()
    }

    /// Checks if the expression is a name that isn't a literal.
    pub(crate) fn is_identifier(&self) -> bool {
        match self {
            Self::Name(name) => name
                .chars()
                .next()
                .is_some_and(|c: char| c.is_alphabetic() || c == '_' || c == '$'),
            _ => false,
        }
    }
}
