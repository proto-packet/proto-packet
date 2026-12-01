use crate::rust::{MemberContext, TypedField};
use crate::{FieldLayout, FieldPresence};

/// What the generator knows about a field of a struct.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct StructFieldContext {
    member: MemberContext,
    layout: FieldLayout,
    presence: FieldPresence,
}

impl StructFieldContext {
    //! Construction

    /// Creates a new [StructFieldContext].
    pub(crate) const fn new(
        member: MemberContext,
        layout: FieldLayout,
        presence: FieldPresence,
    ) -> Self {
        Self {
            member,
            layout,
            presence,
        }
    }
}

impl StructFieldContext {
    //! Properties

    /// Gets the layout.
    pub(crate) fn layout(&self) -> FieldLayout {
        self.layout
    }

    /// Gets how the field tells that it is present.
    pub(crate) fn presence(&self) -> FieldPresence {
        self.presence
    }
}

impl TypedField for StructFieldContext {
    fn member(&self) -> &MemberContext {
        &self.member
    }
}
