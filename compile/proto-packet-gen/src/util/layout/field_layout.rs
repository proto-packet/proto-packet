/// The layout of a field of a struct.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum FieldLayout {
    /// A field stored in whole bytes.
    Bytes {
        /// The offset of the first byte.
        offset: usize,

        /// The number of bytes.
        size: usize,
    },

    /// A field stored as a bit.
    Bit {
        /// The offset of the byte.
        offset: usize,

        /// The bit of the byte, where bit 0 is the least significant.
        bit: u8,
    },

    /// A field stored as an entry of the tail, which starts after the end list.
    Tail {
        /// The offset of the end list.
        ends: usize,

        /// The number of ends in the end list, which is one less than the number of entries.
        count: usize,

        /// The index of the entry.
        index: usize,
    },
}
