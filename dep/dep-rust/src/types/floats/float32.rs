use crate::types::floats::impl_float::impl_float;

/// A 32-bit floating point number.
///
/// # Note
/// - `-0.0` is normalized to `0.0`.
/// - `NaN` is normalized to [Float32::NAN_BITS].
/// - Implements `Eq` and `Hash` based on bits, and `Ord` by number with the `NaN` last.
#[must_use]
#[derive(Copy, Clone, Default)]
#[repr(transparent)]
pub struct Float32 {
    value: f32,
}

impl_float!(Float32, f32, u32, 0x7FC0_0000);
