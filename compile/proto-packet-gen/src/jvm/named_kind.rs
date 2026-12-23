use proto_packet_tree::TypeDec;

/// The kind of a named type.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) enum NamedKind {
    Struct,
    Message,
    Enum,
    Variant,
    Service,
}

impl NamedKind {
    //! Construction

    /// Gets the kind of the `type_dec`.
    pub(crate) const fn of(type_dec: &TypeDec) -> Self {
        match type_dec {
            TypeDec::Struct(_) => Self::Struct,
            TypeDec::Message(_) => Self::Message,
            TypeDec::Enum(_) => Self::Enum,
            TypeDec::Variant(_) => Self::Variant,
            TypeDec::Service(_) => Self::Service,
        }
    }
}
