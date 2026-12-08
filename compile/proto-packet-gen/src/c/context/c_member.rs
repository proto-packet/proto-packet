use crate::Docs;
use crate::c::CType;
use proto_packet_tree::{CaseNameRef, FieldNameRef};

/// A field or a case of a type declaration, with its names in C.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct CMember<'a> {
    /// The name in the schema, which is also its name in JSON.
    pub(crate) name: CMemberName<'a>,

    /// The member of the C struct or union, or empty for an enum case.
    pub(crate) member: String,

    /// The constant of the tag number of an enum case or a variant case, or empty for a field.
    pub(crate) constant: String,

    /// The C type, or `None` for an enum case or a variant case with no value.
    pub(crate) c_type: Option<CType>,

    /// The tag number of a message field or a case, or 0 for a struct field.
    pub(crate) tag: u16,

    /// The docs.
    pub(crate) docs: Docs,
}

/// The name in the schema of a field or a case.
#[must_use]
#[derive(Copy, Clone, Debug)]
pub(crate) enum CMemberName<'a> {
    /// The name of a field.
    Field(FieldNameRef<'a>),

    /// The name of a case.
    Case(CaseNameRef<'a>),
}

impl<'a> CMemberName<'a> {
    //! Properties

    /// Gets the name.
    pub(crate) fn value(self) -> &'a str {
        match self {
            Self::Field(name) => name.value(),
            Self::Case(name) => name.value(),
        }
    }
}
