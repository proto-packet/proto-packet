use crate::var::impl_type::impl_type;

impl_type! {
    /// An integer type.
    IntegerType {
        /// An unsigned 8-bit integer.
        UnsignedInt8: "u8",

        /// An unsigned 16-bit integer.
        UnsignedInt16: "u16",

        /// An unsigned 32-bit integer.
        UnsignedInt32: "u32",

        /// An unsigned 64-bit integer.
        UnsignedInt64: "u64",

        /// An unsigned 128-bit integer.
        UnsignedInt128: "u128",

        /// A signed 8-bit integer.
        SignedInt8: "i8",

        /// A signed 16-bit integer.
        SignedInt16: "i16",

        /// A signed 32-bit integer.
        SignedInt32: "i32",

        /// A signed 64-bit integer.
        SignedInt64: "i64",

        /// A signed 128-bit integer.
        SignedInt128: "i128",
    }
}
