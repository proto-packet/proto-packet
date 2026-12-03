use crate::rust::RustGenerator;
use code_gen::WithStatements;
use code_gen::rust::{Function, UnsafeBlock};

impl RustGenerator {
    //! Unsafe Blocks

    /// Adds the unsafe `statements` to the `function`, as one unsafe block & an empty line.
    ///
    /// # Note
    /// - The `support` module is imported before the block when the statements use it.
    pub(crate) fn add_unsafe_statements(&self, function: &mut Function, statements: Vec<String>) {
        self.add_unsafe_block(function, statements, true);
    }

    /// Adds the unsafe statements to the `function`, as one unsafe block.
    ///
    /// # Note
    /// - The `statements` fn makes the statements with the `support` path it is given.
    /// - A single statement is one line with the full path of the `support` module.
    /// - A run of statements is a block, & the `support` module is imported when they use it.
    pub(crate) fn add_unsafe_run<S>(&self, function: &mut Function, statements: S)
    where
        S: Fn(&str) -> Vec<String>,
    {
        let run: Vec<String> = statements(Self::SUPPORT_LOCAL);
        if run.len() == 1 {
            for statement in statements(Self::SUPPORT) {
                function.add_semi(format!("unsafe {{ {statement} }}"));
            }
        } else {
            self.add_unsafe_block(function, run, false);
        }
    }

    /// Adds the unsafe `statements` to the `function`, as one unsafe block.
    ///
    /// # Note
    /// - The `support` module is imported before the block when the statements use it.
    /// - The block is followed by an empty line if `empty_line`.
    fn add_unsafe_block(&self, function: &mut Function, statements: Vec<String>, empty_line: bool) {
        self.add_support_import_if_used(function, &statements);
        if let Some(block) = self.unsafe_block(statements) {
            function.add_statement(block);
            if empty_line {
                function.add_empty_line();
            }
        }
    }

    /// Adds the import of the `support` module to the `function` if a statement uses it.
    pub(crate) fn add_support_import_if_used(
        &self,
        function: &mut Function,
        statements: &[String],
    ) {
        let prefix: String = format!("{}::", Self::SUPPORT_LOCAL);
        if statements
            .iter()
            .any(|statement: &String| statement.contains(prefix.as_str()))
        {
            self.add_support_import(function);
        }
    }

    /// Adds the import of the `support` module of the runtime to the start of the `function`.
    ///
    /// # Note
    /// - The import is in the function, since the name could be taken in the file.
    pub(crate) fn add_support_import(&self, function: &mut Function) {
        function.add_semi(format!("use {}", Self::SUPPORT));
        function.add_empty_line();
    }

    /// Gets the one unsafe block of the `statements`, if there are any.
    pub(crate) fn unsafe_block(&self, statements: Vec<String>) -> Option<UnsafeBlock> {
        if statements.is_empty() {
            return None;
        }
        let mut block: UnsafeBlock = UnsafeBlock::default();
        for statement in statements {
            block.add_semi(statement);
        }
        Some(block)
    }
}
