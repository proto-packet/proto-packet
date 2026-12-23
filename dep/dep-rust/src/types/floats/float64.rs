use crate::types::floats::impl_float::impl_float;

/// A 64-bit floating point number.
///
/// # Note
/// - `-0.0` is normalized to `0.0`.
/// - `NaN` is normalized to [Float64::NAN_BITS].
/// - Implements `Eq` and `Hash` based on bits, and `Ord` by number with the `NaN` last.
#[must_use]
#[derive(Copy, Clone, Default)]
#[repr(transparent)]
pub struct Float64 {
    value: f64,
}

impl_float!(Float64, f64, u64, 0x7FF8_0000_0000_0000);
