use crate::rust::{RustGenerator, TypeDecContext, TypedField};
use code_gen::WithStatements;
use code_gen::rust::{Function, Receiver, Signature, Var, WithReceiver, WithResult, WithVarParams};

impl RustGenerator {
    //! Constants

    /// The levels that are left for a value in a struct, a message or a variant.
    ///
    /// # Note
    /// - A struct, a message or a variant is a level itself.
    pub(crate) const LEVELS_BELOW: &str = "levels - 1";

    /// The name of the `Element` function that gets its length with the levels left for it.
    pub(crate) const ELEMENT_LEN_NESTED: &str = "element_len_nested";

    /// The name of the `Source` function that gets its length with the levels left for it.
    pub(crate) const SOURCE_LEN_NESTED: &str = "source_len_nested";
}

impl RustGenerator {
    //! Levels
    //!
    //! # Note
    //! - Only a type that counts its levels has code for them.
    //! - A value of any other type fits wherever its type does.
    //! - The runtime checks the most levels of a type that doesn't count them.
    //! - A value is validated when it is read & gets its length before it is written.
    //! - The levels of a value are counted in its validation & in its length.

    /// Checks if the `field` of the type is read & written with the levels that are left for it.
    ///
    /// # Note
    /// - Only a type that counts its levels reads & writes its fields with levels.
    /// - A field that can't hold a struct, a message or a variant doesn't need levels.
    pub(crate) fn is_nested_field<C>(&self, context: &C, field: &C::Field) -> bool
    where
        C: TypeDecContext,
    {
        context.levels().is_counted() && field.levels().is_nesting()
    }

    /// Gets the signature of the function with the `name` that gets the length of a value.
    ///
    /// # Note
    /// - The function takes the levels that are left for the value.
    pub(crate) fn len_nested_signature(&self, name: &str) -> Signature {
        Signature::from(name)
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("levels", "usize")))
            .with_result(format!("Result<usize, {}>", Self::DECODE_ERROR))
    }

    /// Generates the start of the function with the `name` that gets the length of a value.
    ///
    /// # Note
    /// - The value is of a type that counts its levels.
    /// - The function takes the levels that are left for the value.
    /// - A struct, a message or a variant needs one of the levels, & each value in it has one less.
    pub(crate) fn gen_len_nested(&self, name: &str) -> Function {
        Function::from(self.len_nested_signature(name))
            .with_semi(format!("{}::check_nested_levels(levels, 1)?", Self::IO))
    }

    /// Gets the expression of the length of a native value that nothing holds.
    ///
    /// # Note
    /// - The value is of a type that counts its levels.
    pub(crate) fn native_len_with_levels(&self) -> String {
        format!(
            "{}::Element::{}(self, {}::MAX_NESTED_LEVELS)",
            Self::IO,
            Self::ELEMENT_LEN_NESTED,
            Self::IO
        )
    }

    /// Gets the expression of the length of a builder that nothing holds.
    ///
    /// # Note
    /// - The builder is of a type that counts its levels.
    pub(crate) fn builder_len_with_levels(&self) -> String {
        format!(
            "{}::Source::{}(self, {}::MAX_NESTED_LEVELS)",
            Self::BUILD,
            Self::SOURCE_LEN_NESTED,
            Self::IO
        )
    }
}
