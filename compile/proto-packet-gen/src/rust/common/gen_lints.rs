use crate::rust::{RustGenerator, TypeDecContext, TypedField};
use code_gen::{Block, WithStatements};

impl RustGenerator {
    //! Lints
    //!
    //! # Note
    //! - Only compiler lints are allowed here.
    //! - A crate of generated code allows clippy lints in its `[lints]` table.

    /// Generates the start of a file that allows the lints its names break.
    ///
    /// # Note
    /// - The `camel_names` are linted as camel case, & the `snake_names` as snake case.
    pub(crate) fn gen_lints(&self, camel_names: &[&str], snake_names: &[&str]) -> Block {
        let mut lints: Vec<&str> = Vec::default();
        if !camel_names
            .iter()
            .all(|name: &&str| self.is_camel_case(name))
        {
            lints.push("non_camel_case_types");
        }
        if !snake_names
            .iter()
            .all(|name: &&str| self.is_snake_case(name))
        {
            lints.push("non_snake_case");
        }
        let mut block: Block = Block::default();
        if !lints.is_empty() {
            block.add_literal(format!("#![allow({})]", lints.join(", ")));
            block.add_empty_line();
        }
        block
    }

    /// Generates the start of a file of the type declaration with fields.
    ///
    /// # Note
    /// - The fields are linted as snake case, since they are fields & functions.
    pub(crate) fn gen_field_lints<C>(&self, context: &C) -> Block
    where
        C: TypeDecContext,
    {
        let fields: Vec<&str> = context
            .fields()
            .iter()
            .map(|field: &C::Field| field.rust_name())
            .collect();
        self.gen_lints(&[context.rust_name()], &fields)
    }

    /// Generates the start of a file of the type declaration with cases.
    ///
    /// # Note
    /// - The cases are linted as camel case, since they are cases of a Rust enum.
    pub(crate) fn gen_case_lints<C>(&self, context: &C) -> Block
    where
        C: TypeDecContext,
    {
        let mut names: Vec<&str> = vec![context.rust_name()];
        names.extend(
            context
                .fields()
                .iter()
                .map(|case: &C::Field| case.rust_name()),
        );
        self.gen_lints(&names, &[])
    }
}
