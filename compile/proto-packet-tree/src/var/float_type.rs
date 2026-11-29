use crate::var::impl_type::impl_type;

impl_type! {
    /// A float type.
    FloatType {
        /// A 32-bit float.
        Float32: "f32",

        /// A 64-bit float.
        Float64: "f64",
    }
}
