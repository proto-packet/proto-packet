use crate::var::impl_type::impl_type;

impl_type! {
    /// A probability type represented as an unsigned integer `n` over `max`.
    ///
    /// Both 0 and 1 are exact.
    ProbabilityType {
        /// A probability with 8 bits. (u8)
        Probability8: "p8",

        /// A probability with 16 bits. (u16)
        Probability16: "p16",

        /// A probability with 32 bits. (u32)
        Probability32: "p32",
    }
}
