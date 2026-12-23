/// A bit of the bits of a struct.
///
/// # Note
/// - An optional field can have a presence bit, and a `bool` field has a value bit.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct StructBit {
    field: usize,
    bit: u8,
    is_presence: bool,
}

impl StructBit {
    //! Construction

    /// Creates the bit at the `bit` of its byte, of the field with the `field` index.
    ///
    /// # Note
    /// - The bit is the presence of the field when it `is_presence`, and its value when it isn't.
    pub(crate) const fn new(field: usize, bit: u8, is_presence: bool) -> Self {
        Self {
            field,
            bit,
            is_presence,
        }
    }
}

impl StructBit {
    //! Properties

    /// Gets the index of the field.
    #[must_use]
    pub const fn field(self) -> usize {
        self.field
    }

    /// Gets the bit of its byte, where bit 0 is the least significant.
    #[must_use]
    pub const fn bit(self) -> u8 {
        self.bit
    }

    /// Checks if the bit is the presence of the field, and not its value.
    #[must_use]
    pub const fn is_presence(self) -> bool {
        self.is_presence
    }
}
