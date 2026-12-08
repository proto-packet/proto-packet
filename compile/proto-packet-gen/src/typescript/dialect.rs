use crate::Language;

/// A dialect of the generated script code: TypeScript, or JavaScript with a declaration file.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub(crate) enum Dialect {
    /// TypeScript: a `.ts` file for each schema file, with its types & its code.
    TypeScript,

    /// JavaScript: a `.js` file for each schema file, with its code, & a `.d.ts` file of its types.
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

    /// Gets the extension of the code files & of the paths they import.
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
