use crate::Docs;
use proto_packet_tree::TypeTag;

/// A case of a variant, as the generated code holds it.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct VariantCaseContext<'a> {
    name: &'a str,
    ident: String,
    tag_number: u16,
    value_tag: Option<&'a TypeTag>,
    docs: Docs,
}

impl<'a> VariantCaseContext<'a> {
    //! Construction

    /// Creates a new [VariantCaseContext].
    ///
    /// # Note
    /// - The `name` is in the schema and the `ident` is the C# case class.
    pub(crate) const fn new(
        name: &'a str,
        ident: String,
        tag_number: u16,
        value_tag: Option<&'a TypeTag>,
        docs: Docs,
    ) -> Self {
        Self {
            name,
            ident,
            tag_number,
            value_tag,
            docs,
        }
    }
}

impl<'a> VariantCaseContext<'a> {
    //! Properties

    /// Gets the name in the schema, which is also its name in JSON.
    pub(crate) const fn name(&self) -> &'a str {
        self.name
    }

    /// Gets the C# case class.
    pub(crate) fn ident(&self) -> &str {
        self.ident.as_str()
    }

    /// Gets the tag number.
    pub(crate) const fn tag_number(&self) -> u16 {
        self.tag_number
    }

    /// Gets the type tag of the value, or `None` when the case has no value.
    pub(crate) const fn value_tag(&self) -> Option<&'a TypeTag> {
        self.value_tag
    }

    /// Gets the docs.
    pub(crate) const fn docs(&self) -> &Docs {
        &self.docs
    }
}
