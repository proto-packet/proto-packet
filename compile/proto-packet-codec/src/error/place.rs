use std::fmt::{Display, Formatter};

/// The place of a value in the whole value that is decoded or encoded.
#[must_use]
#[derive(Copy, Clone, Debug)]
pub(crate) enum Place<'a> {
    /// The whole value.
    Whole,

    /// A field of a struct or a message, or the case of a variant.
    Member {
        /// The place of the value with the member.
        holder: &'a Place<'a>,

        /// The name of the member.
        name: &'a str,
    },

    /// An element of a list, an array or a set, or an entry of a map.
    Element {
        /// The place of the value with the element.
        holder: &'a Place<'a>,

        /// The index of the element.
        index: usize,
    },
}

impl Place<'_> {
    //! Construction

    /// Gets the place of the member with the `name`.
    pub(crate) const fn member<'b>(&'b self, name: &'b str) -> Place<'b> {
        Place::Member { holder: self, name }
    }

    /// Gets the place of the element at the `index`.
    pub(crate) const fn element(&self, index: usize) -> Place<'_> {
        Place::Element {
            holder: self,
            index,
        }
    }
}

impl Display for Place<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Whole => Ok(()),
            Self::Member {
                holder: Self::Whole,
                name,
            } => f.write_str(name),
            Self::Member { holder, name } => write!(f, "{holder}.{name}"),
            Self::Element { holder, index } => write!(f, "{holder}[{index}]"),
        }
    }
}
