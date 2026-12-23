use crate::java::JavaGenerator;
use crate::{escape, is_listed};

impl JavaGenerator {
    //! Constants

    /// The Java keywords, literals and contextual keywords, one on each line.
    ///
    /// # Note
    /// - A name in the list gets a trailing `_`, whether it is a type, a field or a local.
    const KEYWORDS: &str = include_str!("java_keywords.txt");

    /// The `java.lang` types the generated code uses without a package, one on each line.
    ///
    /// # Note
    /// - A type or a case with one of these names would hide the `java.lang` type.
    const JAVA_LANG_TYPES: &str = include_str!("java_lang_types.txt");
}

impl JavaGenerator {
    //! Lists

    /// Checks if the `name` is a Java keyword, literal or contextual keyword.
    pub(crate) fn is_keyword(&self, name: &str) -> bool {
        is_listed(Self::KEYWORDS, name)
    }

    /// Checks if the `name` is a `java.lang` type the generated code uses without a package.
    pub(crate) fn is_java_lang_type(&self, name: &str) -> bool {
        is_listed(Self::JAVA_LANG_TYPES, name)
    }

    /// Gets the `name` with a trailing `_` if it is a keyword.
    pub(crate) fn ident(&self, name: &str) -> String {
        escape(name, self.is_keyword(name))
    }
}

impl JavaGenerator {
    //! Literals

    /// Gets the Java string literal of the `text`.
    pub(crate) fn string_literal(&self, text: &str) -> String {
        let mut literal: String = String::with_capacity(text.len() + 2);
        literal.push('"');
        for c in text.chars() {
            match c {
                '"' => literal.push_str("\\\""),
                '\\' => literal.push_str("\\\\"),
                c if c.is_ascii_graphic() || c == ' ' => literal.push(c),
                c => {
                    let mut units: [u16; 2] = [0; 2];
                    for unit in c.encode_utf16(&mut units) {
                        literal.push_str(format!("\\u{unit:04x}").as_str());
                    }
                }
            }
        }
        literal.push('"');
        literal
    }
}
