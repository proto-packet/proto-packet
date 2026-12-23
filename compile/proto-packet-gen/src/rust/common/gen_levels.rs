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
    //! - A value is validated when it is read and gets its length before it is written.
    //! - The levels of a value are counted in its validation and in its length.

    /// Checks if the `field` of the type is read and written with the levels that are left for it.
    ///
    /// # Note
    /// - Only a type that counts its levels reads and writes its fields with levels.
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
    fn len_nested_signature(&self, name: &str) -> Signature {
        Signature::from(name)
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("levels", "usize")))
            .with_result(format!("Result<usize, {}>", Self::ERROR))
    }

    /// Generates the start of the function with the `name` that gets the length of a value.
    ///
    /// # Note
    /// - The value is of a type that counts its levels.
    /// - The function takes the levels that are left for the value.
    /// - A struct, a message or a variant needs one of the levels, and each value in it has one
    ///   less.
    pub(crate) fn gen_len_nested(&self, name: &str) -> Function {
        Function::from(self.len_nested_signature(name)).with_semi(format!(
            "{}::check_nested_levels(levels, 1)?",
            Self::SUPPORT
        ))
    }

    /// Gets the expression of the length of a native value or a builder that nothing holds.
    ///
    /// # Note
    /// - The value is of a type that counts its levels.
    pub(crate) fn len_with_levels(&self) -> String {
        format!(
            "{}::Source::{}(self, {}::MAX_NESTED_LEVELS)",
            Self::IO,
            Self::SOURCE_LEN_NESTED,
            Self::IO
        )
    }

    /// Generates the `encoded_len` function of a `noun`, and its length function with levels.
    ///
    /// # Note
    /// - The `add_len` fn adds the statements that get the length to a function.
    /// - A type that counts its levels gets its length where it has the levels left for it.
    /// - Its `encoded_len` then has every level left, since nothing holds it.
    /// - A type that doesn't count its levels has no length function with levels.
    pub(crate) fn gen_len_functions<C, F>(
        &self,
        context: &C,
        noun: &str,
        add_len: F,
    ) -> (Function, Option<Function>)
    where
        C: TypeDecContext,
        F: Fn(&mut Function),
    {
        let mut encoded_len: Function = self.gen_encoded_len(noun);
        if !context.levels().is_counted() {
            add_len(&mut encoded_len);
            return (encoded_len, None);
        }
        let mut len_nested: Function = self.gen_len_nested(Self::SOURCE_LEN_NESTED);
        add_len(&mut len_nested);
        encoded_len.add_literal(self.len_with_levels());
        (encoded_len, Some(len_nested))
    }
}
