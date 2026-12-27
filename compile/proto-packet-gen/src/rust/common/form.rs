/// A form of a generated type, with a file of its own.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub(crate) enum Form {
    /// The native type.
    Native,

    /// A read-only view of the encoded type.
    Ref,

    /// A view of the encoded type that can set its fields.
    Mut,

    /// The owned encoded type.
    Buf,

    /// The enum of every form, to get the fields.
    View,

    /// The enum of every form that can set its fields.
    ViewMut,

    /// The fields as borrowed data, to encode without the native type.
    Builder,
}

impl Form {
    //! Constants

    /// The forms of a struct, all of them.
    pub(crate) const STRUCT: [Self; 7] = [
        Self::Native,
        Self::Ref,
        Self::Mut,
        Self::Buf,
        Self::View,
        Self::ViewMut,
        Self::Builder,
    ];

    /// The forms of a message.
    ///
    /// # Note
    /// - A message changes size when a field is added or removed, so a message has no mut.
    pub(crate) const MESSAGE: [Self; 5] = [
        Self::Native,
        Self::Ref,
        Self::Buf,
        Self::View,
        Self::Builder,
    ];

    /// The forms of a variant.
    ///
    /// # Note
    /// - A variant changes size when its case changes, so a variant has no mut.
    pub(crate) const VARIANT: [Self; 5] = [
        Self::Native,
        Self::Ref,
        Self::Buf,
        Self::View,
        Self::Builder,
    ];

    /// The form of an enum.
    ///
    /// # Note
    /// - An enum is a `Copy` value that is read and written whole, so it has no encoded forms.
    pub(crate) const ENUM: [Self; 1] = [Self::Native];

    /// The form of a service.
    ///
    /// # Note
    /// - A service holds no values, so it is one file with its trait and its wrapper.
    pub(crate) const SERVICE: [Self; 1] = [Self::Native];
}

impl Form {
    //! Properties

    /// Checks if the form writes encoded data without the native type.
    pub(crate) const fn is_writer(self) -> bool {
        matches!(self, Self::Mut | Self::Buf | Self::ViewMut | Self::Builder)
    }

    /// Gets the suffix of the name of the form's type.
    pub(crate) const fn type_suffix(self) -> &'static str {
        match self {
            Self::Native => "",
            Self::Ref => "Ref",
            Self::Mut => "Mut",
            Self::Buf => "Buf",
            Self::View => "View",
            Self::ViewMut => "ViewMut",
            Self::Builder => "Builder",
        }
    }

    /// Gets the suffix of the name of the form's file.
    pub(crate) const fn file_suffix(self) -> &'static str {
        match self {
            Self::Native => "",
            Self::Ref => "_ref",
            Self::Mut => "_mut",
            Self::Buf => "_buf",
            Self::View => "_view",
            Self::ViewMut => "_view_mut",
            Self::Builder => "_builder",
        }
    }
}
