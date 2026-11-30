use crate::rust::StructFieldContext;

/// A bit of the bits of a struct.
#[must_use]
#[derive(Copy, Clone, Debug)]
pub(crate) enum StructBit<'a> {
    /// The value of a `bool` field.
    Value(&'a StructFieldContext),

    /// The presence of an optional field.
    Presence(&'a StructFieldContext),
}
