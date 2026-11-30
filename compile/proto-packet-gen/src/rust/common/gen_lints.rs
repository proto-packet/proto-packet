use crate::rust::{RustGenerator, TypeDecContext, TypedField};
use code_gen::{Block, WithStatements};

impl RustGenerator {
    //! Lints

    /// Generates the start of a file of the type declaration.
    ///
    /// # Note
    /// - The start allows the lints that the names of the type declaration break.
    pub(crate) fn gen_lints<C>(&self, context: &C) -> Block
    where
        C: TypeDecContext,
    {
        let lints: Vec<&str> = self.lints(context);
        let mut block: Block = Block::default();
        if !lints.is_empty() {
            block.add_literal(format!("#![allow({})]", lints.join(", ")));
            block.add_empty_line();
        }
        block
    }

    /// Gets the compiler lints the names of the type declaration break.
    ///
    /// # Note
    /// - Clippy lints aren't allowed here.
    /// - A crate of generated code allows clippy lints in its `[lints]` table.
    fn lints<C>(&self, context: &C) -> Vec<&'static str>
    where
        C: TypeDecContext,
    {
        let fields: &[C::Field] = context.fields();
        let mut lints: Vec<&'static str> = Vec::default();
        if !self.is_camel_case(context.rust_name()) {
            lints.push("non_camel_case_types");
        }
        if fields.iter().any(|field: &C::Field| {
            field
                .rust_name()
                .bytes()
                .any(|c: u8| c.is_ascii_uppercase())
        }) {
            lints.push("non_snake_case");
        }
        lints
    }
}
