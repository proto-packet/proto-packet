use proto_packet_tree::TypeDec;

/// A form of a struct, a message or a variant, which is a type of its own.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) enum Form {
    /// The read-only view of the checked bytes of a value.
    Ref,

    /// The owned bytes of a value, with setters that rewrite them.
    Buf,

    /// The view of the bytes of a struct, with setters of its fixed-size fields.
    Mut,

    /// The fields of a value, which it encodes without creating the value.
    Builder,

    /// The interface of the getters, which the value, its ref and its buf share.
    View,

    /// The interface of the setters of the fixed-size fields of a struct, which its forms share.
    ViewMut,
}

impl Form {
    //! Forms

    /// Gets the forms of the `type_dec`.
    pub(crate) fn of(type_dec: &TypeDec) -> &'static [Self] {
        match type_dec {
            TypeDec::Struct(_) => &[
                Self::Ref,
                Self::Buf,
                Self::Mut,
                Self::Builder,
                Self::View,
                Self::ViewMut,
            ],
            TypeDec::Message(_) | TypeDec::Variant(_) => {
                &[Self::Ref, Self::Buf, Self::Builder, Self::View]
            }
            TypeDec::Enum(_) | TypeDec::Service(_) => &[],
        }
    }

    /// Gets the name of the form of the type with the `type_name`. (ex: `PointRef`)
    pub(crate) fn name(self, type_name: &str) -> String {
        let suffix: &str = match self {
            Self::Ref => "Ref",
            Self::Buf => "Buf",
            Self::Mut => "Mut",
            Self::Builder => "Builder",
            Self::View => "View",
            Self::ViewMut => "ViewMut",
        };
        format!("{type_name}{suffix}")
    }
}
