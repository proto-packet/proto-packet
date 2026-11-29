/// How a field of a struct tells that it is present.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum FieldPresence {
    /// The field isn't optional, so it is always present.
    Required,

    /// The field has a presence bit, which is 1 when the field is present.
    Bit {
        /// The offset of the byte.
        offset: usize,

        /// The bit of the byte, where bit 0 is the least significant.
        bit: u8,
    },

    /// The field is absent when its bytes are zeros. (ex: an optional enum)
    Zero,

    /// The field is absent when its entry of the tail is empty. (ex: an optional variant)
    Empty,
}

impl FieldPresence {
    //! Properties

    /// Checks if the field is optional.
    #[must_use]
    pub const fn is_optional(self) -> bool {
        !matches!(self, Self::Required)
    }
}
