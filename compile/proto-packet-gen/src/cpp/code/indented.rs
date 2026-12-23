use code_gen::{Block, CodeBuffer, Statement};

/// A block one indent level deeper than the code around it.
#[must_use]
pub(crate) struct Indented {
    block: Block,
}

impl Indented {
    //! Construction

    /// Creates the [Indented].
    pub(crate) fn new(block: Block) -> Self {
        Self { block }
    }
}

impl Statement for Indented {
    fn write(&self, b: &mut CodeBuffer, level: usize) {
        self.block.write(b, level + 1);
    }
}
