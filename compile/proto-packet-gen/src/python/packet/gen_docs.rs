use crate::Docs;
use crate::python::{PyCode, PythonGenerator};
use proto_packet_tree::{TypeDec, WithComments, WithDeprecated};

impl PythonGenerator {
    //! Constants

    /// The paragraph of a docstring that marks an element deprecated.
    const DEPRECATED: &str = "Deprecated.";
}

impl PythonGenerator {
    //! Docs

    /// Adds the docstring of the `type_dec` to the `code`.
    pub(crate) fn add_type_docs(&self, code: &mut PyCode, type_dec: &TypeDec) {
        code.docstring(&Docs::of_type(type_dec).markdown_lines(Self::DEPRECATED));
    }

    /// Adds the docstring of the `member` of a type to the `code`, if it has one.
    pub(crate) fn add_member_docs<M>(&self, code: &mut PyCode, member: &M)
    where
        M: WithComments + WithDeprecated,
    {
        code.docstring(&self.member_doc_lines(member));
    }

    /// Gets the lines of the docstring of the `member` of a type.
    pub(crate) fn member_doc_lines<M>(&self, member: &M) -> Vec<String>
    where
        M: WithComments + WithDeprecated,
    {
        Docs::of_member(member).prose(Self::DEPRECATED)
    }
}
