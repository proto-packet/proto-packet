use crate::var::impl_type::impl_type;

impl_type! {
    /// A float type.
    FloatType {
        /// A 16-bit float.
        Float16: "f16",

        /// A 32-bit float.
        Float32: "f32",

        /// A 64-bit float.
        Float64: "f64",

        /// A 128-bit float.
        Float128: "f128",
    }
}
