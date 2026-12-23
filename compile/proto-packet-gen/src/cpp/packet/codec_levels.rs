use crate::TypeLevels;
use crate::cpp::Check;
use code_gen::{Block, WithStatements};

/// How the codec of a struct, a message or a variant takes the levels left for its values.
///
/// # Note
/// - Only a type that counts its levels takes them, enters its level and passes the rest on.
/// - Any other type is called without them, as its values fit wherever its type does.
/// - The runtime checks the most levels of such a type instead. (see `with_levels`)
#[must_use]
#[derive(Copy, Clone, Debug)]
pub(crate) struct CodecLevels {
    levels: TypeLevels,
}

impl CodecLevels {
    //! Construction

    /// Creates a new [CodecLevels] of a type with the `levels`.
    pub(crate) const fn new(levels: TypeLevels) -> Self {
        Self { levels }
    }
}

impl CodecLevels {
    //! Properties

    /// Checks if the codec takes the levels.
    pub(crate) const fn is_counted(self) -> bool {
        self.levels.is_counted()
    }
}

impl CodecLevels {
    //! Code

    /// Gets the parameter of the levels, after the other parameters. (ex: `, int levels`)
    pub(crate) const fn param(self) -> &'static str {
        if self.is_counted() {
            ", int levels"
        } else {
            ""
        }
    }

    /// Gets the argument that passes the levels on, after the other arguments. (ex: `, levels`)
    ///
    /// # Note
    /// - A call without them has every level left, which fits what a type that doesn't count holds.
    pub(crate) const fn arg(self) -> &'static str {
        if self.is_counted() { ", levels" } else { "" }
    }

    /// Gets the start of a function that measures, reads or checks a value, which enters its level.
    pub(crate) fn enter(self) -> Block {
        let block: Block = Block::default();
        if self.is_counted() {
            block.with_statement(Check::new("enter_level(levels)"))
        } else {
            block
        }
    }

    /// Gets the traits of a codec that doesn't take the levels, which tell the runtime its most.
    pub(crate) fn traits(self) -> Option<Block> {
        match (self.is_counted(), self.levels.most()) {
            (false, Some(most)) => Some(
                Block::default()
                    .with_semi("static constexpr bool takes_levels = false")
                    .with_semi(format!("static constexpr int most_levels = {most}")),
            ),
            _ => None,
        }
    }
}
