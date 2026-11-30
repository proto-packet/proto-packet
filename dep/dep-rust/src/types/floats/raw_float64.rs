use crate::types::floats::impl_raw_float::impl_raw_float;

/// A 64-bit floating point number that isn't normalized, so it keeps its bits.
///
/// # Note
/// - `-0.0` & `0.0` are two values, & so are two NaNs with different bits.
/// - Implements `Eq` & `Hash` based on bits, & `Ord` by the total order of IEEE 754.
/// - So `-0.0` is before `0.0`, & a NaN is first or last by its sign.
#[must_use]
#[derive(Copy, Clone, Default)]
#[repr(transparent)]
pub struct RawFloat64 {
    value: f64,
}

impl_raw_float!(RawFloat64, f64, u64);
