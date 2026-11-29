use std::fmt::{Display, Formatter};

/// A language of generated code.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum Language {
    /// Rust.
    Rust,
}

impl Language {
    //! Properties

    /// Gets the name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Rust => "Rust",
        }
    }
}

impl Display for Language {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}
