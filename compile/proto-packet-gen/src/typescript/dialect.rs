use crate::Language;

/// A dialect of the generated script code.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub(crate) enum Dialect {
    /// TypeScript, with a `.ts` file for each schema file.
    TypeScript,

    /// JavaScript, with a `.js` file and a `.d.ts` file for each schema file.
    JavaScript,
}

impl Dialect {
    //! Properties

    /// Gets the language.
    pub(crate) const fn language(self) -> Language {
        match self {
            Self::TypeScript => Language::TypeScript,
            Self::JavaScript => Language::JavaScript,
        }
    }

    /// Gets the extension of the code files and of the paths they import.
    pub(crate) const fn extension(self) -> &'static str {
        match self {
            Self::TypeScript => "ts",
            Self::JavaScript => "js",
        }
    }

    /// Checks if the dialect writes the types in the code files.
    #[must_use]
    pub(crate) const fn is_typed(self) -> bool {
        matches!(self, Self::TypeScript)
    }
}
