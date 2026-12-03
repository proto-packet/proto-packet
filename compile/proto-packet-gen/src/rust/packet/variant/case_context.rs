use crate::rust::{EmptyCaseContext, VariantCaseContext};

/// A case of a variant, with a value or without one.
#[derive(Copy, Clone, Debug)]
pub(crate) enum CaseContext<'a> {
    /// A case with a value.
    Value(&'a VariantCaseContext),

    /// A case without a value.
    Empty(&'a EmptyCaseContext),
}
