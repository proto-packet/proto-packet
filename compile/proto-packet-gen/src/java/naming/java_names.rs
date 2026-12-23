use crate::java::JavaGenerator;
use crate::jvm::JvmNames;
use crate::{escape, is_listed};

impl JavaGenerator {
    //! Constants

    /// The Java keywords, literals and contextual keywords, one on each line.
    ///
    /// # Note
    /// - A name in the list gets a trailing `_`, whether it is a type, a field or a local.
    pub(super) const KEYWORDS: &str = include_str!("java_keywords.txt");

    /// The `java.lang` types the generated code uses without a package, one on each line.
    ///
    /// # Note
    /// - A type or a case with one of these names would hide the `java.lang` type.
    pub(crate) const JAVA_LANG_TYPES: &str = include_str!("java_lang_types.txt");
}

impl JavaGenerator {
    //! Lists

    /// Checks if the `name` is a `java.lang` type the generated code uses without a package.
    pub(crate) fn is_java_lang_type(&self, name: &str) -> bool {
        is_listed(Self::JAVA_LANG_TYPES, name)
    }

    /// Gets the `name` with a trailing `_` if it is a keyword.
    pub(crate) fn ident(&self, name: &str) -> String {
        escape(name, self.is_keyword(name))
    }
}
