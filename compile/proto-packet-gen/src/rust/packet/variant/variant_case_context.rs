use crate::rust::{MemberContext, TypedField};

/// What the generator knows about a case of a variant.
///
/// # Note
/// - A case is gotten like an optional field, since a variant holds it or it doesn't.
/// - The generated code gets a case by its getter, so the identifier of a case is its getter.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct VariantCaseContext {
    member: MemberContext,
    getter_ident: String,
    tag_number: u16,
}

impl VariantCaseContext {
    //! Construction

    /// Creates a new [VariantCaseContext].
    pub(crate) const fn new(member: MemberContext, getter_ident: String, tag_number: u16) -> Self {
        Self {
            member,
            getter_ident,
            tag_number,
        }
    }
}

impl VariantCaseContext {
    //! Properties

    /// Gets the Rust identifier of the case of the native enum.
    pub(crate) fn case_ident(&self) -> &str {
        self.member.ident()
    }

    /// Gets the tag number.
    pub(crate) fn tag_number(&self) -> u16 {
        self.tag_number
    }
}

impl TypedField for VariantCaseContext {
    fn member(&self) -> &MemberContext {
        &self.member
    }

    fn noun(&self) -> &'static str {
        "case"
    }

    fn ident(&self) -> &str {
        self.getter_ident.as_str()
    }
}
