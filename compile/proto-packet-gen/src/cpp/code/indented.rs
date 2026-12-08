use code_gen::{Block, CodeBuffer, Statement};

/// A block one indent level deeper than the code around it.
#[must_use]
pub(crate) struct Indented(pub(crate) Block);

impl Statement for Indented {
    fn write(&self, b: &mut CodeBuffer, level: usize) {
        self.0.write(b, level + 1);
    }
}
