use crate::rust::PlainCheck;

/// What the generator knows about a plain struct, whose value in memory is its encoded bytes.
///
/// # Note
/// - A plain struct holds numbers, `char`s, `uuid`s, time types, plain structs & their arrays.
/// - A plain struct has no `bool`, optional field or boxed field.
/// - The native struct is `repr(C)`, & its fields have no padding.
/// - A list of plain structs is decoded by a copy of the bytes on a little-endian target.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub(crate) struct PlainStruct {
    align: usize,
    check: PlainCheck,
}

impl PlainStruct {
    //! Construction

    /// Creates the [PlainStruct].
    pub(crate) const fn new(align: usize, check: PlainCheck) -> Self {
        Self { align, check }
    }
}

impl PlainStruct {
    //! Properties

    /// Gets the alignment of the native struct, which is the largest any target gives it.
    #[must_use]
    pub(crate) const fn align(self) -> usize {
        self.align
    }

    /// Gets what back-to-back values of the struct are checked for.
    pub(crate) const fn check(self) -> PlainCheck {
        self.check
    }
}
