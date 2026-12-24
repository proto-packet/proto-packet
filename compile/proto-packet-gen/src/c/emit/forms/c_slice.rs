use crate::c::{CContext, CType, CValue};
use proto_packet_tree::TypeTag;

/// How the view of a value is read from the slice of its encoded bytes.
pub(crate) enum CSlice {
    /// The view is the pointer and the length of the slice, with the `cast` of the pointer.
    Pointer {
        /// The cast of the pointer, or nothing.
        cast: &'static str,
    },

    /// The view is a scalar, which the C expression reads.
    Scalar(String),
}

impl CSlice {
    //! Construction

    /// Creates the way to read the view of a value of the `c_type`.
    ///
    /// # Note
    /// - It is `None` for a type whose view the runtime reads. (ex: a `bitset`)
    pub(crate) fn new(context: &CContext<'_>, c_type: &CType) -> Option<Self> {
        match c_type {
            CType::Boxed(base) => Self::new(context, base),
            CType::Scalar(type_tag) => Self::of_scalar(type_tag),
            CType::Named(name) if context.is_enum(name) => Some(Self::of_kind("u16")),
            CType::Named(_)
            | CType::List(_)
            | CType::Set(_)
            | CType::Map(_, _)
            | CType::Array(_, _) => Some(Self::Pointer { cast: "" }),
            CType::Fixed(_) | CType::Option(_) | CType::OptionBox(_) => None,
        }
    }

    /// Creates the way to read a scalar of the `type_tag`.
    fn of_scalar(type_tag: &TypeTag) -> Option<Self> {
        match CValue::scalar_kind(type_tag)? {
            "string" => Some(Self::Pointer {
                cast: "(const char *)",
            }),
            "bigint" => Some(Self::Pointer { cast: "" }),
            "bitset" | "f16" | "f128" => None,
            "bool" => Some(Self::Scalar("slice.data[0] == 1".to_string())),
            "char" => Some(Self::of_kind("u32")),
            "timeofday" => Some(Self::of_kind("u64")),
            kind => Some(Self::of_kind(kind)),
        }
    }

    /// Creates the way to read a scalar with the `pp_read_` function of the `kind`.
    fn of_kind(kind: &str) -> Self {
        Self::Scalar(format!("pp_read_{kind}(slice.data)"))
    }

    /// Creates the way to read the view of the value of an option of the `c_type`.
    pub(crate) fn of_option(context: &CContext<'_>, c_type: &CType) -> Option<Self> {
        match c_type {
            CType::Option(base) | CType::OptionBox(base) => Self::new(context, base),
            _ => None,
        }
    }
}

impl CSlice {
    //! Statements

    /// Gets the statements that set the C `place` to the view of the `slice`.
    pub(crate) fn statements(&self, place: &str) -> Vec<String> {
        match self {
            Self::Pointer { cast } => vec![
                format!("{place}.data = {cast}slice.data"),
                format!("{place}.len = slice.len"),
            ],
            Self::Scalar(read) => vec![format!("{place} = {read}")],
        }
    }

    /// Gets the statements that set the `value` of an option to the view of the `slice`.
    pub(crate) fn option_statements(&self) -> Vec<String> {
        let mut statements: Vec<String> = vec!["value.present = true".to_string()];
        statements.extend(self.statements("value.value"));
        statements
    }
}
