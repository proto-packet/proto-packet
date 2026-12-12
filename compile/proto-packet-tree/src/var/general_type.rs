use crate::var::impl_type::impl_type;

impl_type! {
    /// A general type.
    GeneralType {
        /// A boolean value.
        Boolean: "bool",

        /// A 16-byte identifier.
        Uuid: "uuid",

        /// A Unicode scalar value.
        Character: "char",

        /// A UTF-8 encoded string.
        String: "string",

        /// A compact list of bits.
        Bitset: "bitset",

        /// A signed integer of any size.
        BigInt: "bigint",
    }
}
