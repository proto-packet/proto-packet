use crate::kotlin::KotlinGenerator;
use crate::{ESCAPE, escape, is_listed};

impl KotlinGenerator {
    //! Constants

    /// The Kotlin hard keywords, one on each line.
    ///
    /// # Note
    /// - A name in the list gets a trailing `_`, whether it is a type, a property or a local.
    /// - A soft or a modifier keyword is a valid name, so it isn't in the list.
    const KEYWORDS: &str = include_str!("kotlin_keywords.txt");
}

impl KotlinGenerator {
    //! Keywords

    /// Checks if the `name` is a Kotlin hard keyword.
    pub(crate) fn is_keyword(&self, name: &str) -> bool {
        is_listed(Self::KEYWORDS, name)
    }

    /// Gets the `name` with a trailing `_` if it is a keyword.
    pub(crate) fn ident(&self, name: &str) -> String {
        escape(name, self.is_keyword(name))
    }

    /// Gets the `name` with as many trailing `_` as it takes to not be one of the `taken` names.
    pub(crate) fn free_name<'a, I>(&self, name: &str, taken: I) -> String
    where
        I: IntoIterator<Item = &'a str> + Clone,
    {
        let mut free: String = name.to_string();
        while taken.clone().into_iter().any(|taken: &str| taken == free) {
            free.push_str(ESCAPE);
        }
        free
    }
}

impl KotlinGenerator {
    //! JVM Names

    /// Gets the name of the JVM getter of a property with the `name`. (ex: `getName`)
    ///
    /// # Note
    /// - A name that starts with `is` and then not a lowercase letter is its own getter.
    pub(crate) fn jvm_getter(&self, name: &str) -> String {
        let is_boolean_style: bool = name
            .strip_prefix("is")
            .and_then(|rest: &str| rest.chars().next())
            .is_some_and(|c: char| !c.is_lowercase());
        if is_boolean_style {
            return name.to_string();
        }
        let mut chars: std::str::Chars<'_> = name.chars();
        match chars.next() {
            Some(first) => format!("get{}{}", first.to_uppercase(), chars.as_str()),
            None => "get".to_string(),
        }
    }
}

impl KotlinGenerator {
    //! Literals

    /// Gets the Kotlin string literal of the `text`.
    ///
    /// # Note
    /// - A `$` is escaped, since it would start a template.
    pub(crate) fn string_literal(&self, text: &str) -> String {
        let mut literal: String = String::with_capacity(text.len() + 2);
        literal.push('"');
        for c in text.chars() {
            match c {
                '"' => literal.push_str("\\\""),
                '\\' => literal.push_str("\\\\"),
                '$' => literal.push_str("\\$"),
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
