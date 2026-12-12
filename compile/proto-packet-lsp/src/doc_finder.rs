use crate::{ProjectIndex, SemanticTokenizer, TokenKind};
use lex::lexer::Span;
use proto_packet_gen::Language;
use proto_packet_parse::{
    ConfigTree, EnumTree, ImportTree, MessageTree, ReservedItemTree, ReservedTree, ServiceCallTree,
    ServiceTree, StructTree, TypeDecTree, TypeTagTree, VariantTree,
};
use proto_packet_tree::{FloatType, GeneralType, IntegerType, ProbabilityType, TimeType};
use std::path::Path;

/// The docs of a word of the language: its form & what it is.
#[derive(Clone, Debug)]
pub(crate) struct Doc {
    span: Span,
    form: String,
    text: String,
}

impl Doc {
    //! Properties

    /// Gets the span of the word, in its schema file.
    pub(crate) const fn span(&self) -> Span {
        self.span
    }

    /// Gets the docs as Markdown: the form in a code block, then what it is.
    pub(crate) fn markdown(&self) -> String {
        format!("```pps\n{}\n```\n\n{}", self.form, self.text)
    }
}

/// A finder of the docs of the words of the language: the built-in types, keywords & configs.
#[derive(Copy, Clone, Debug)]
pub(crate) struct DocFinder<'a> {
    index: &'a ProjectIndex,
}

impl<'a> DocFinder<'a> {
    //! Construction

    /// Creates a new [DocFinder] of the schema files of the project of the `index`.
    pub(crate) const fn new(index: &'a ProjectIndex) -> Self {
        Self { index }
    }
}

impl DocFinder<'_> {
    //! Find

    /// Finds the docs of the word at the byte `offset` of the schema file at the `path`.
    ///
    /// # Note
    /// - A word is a built-in type, a keyword or the name of a config a generator reads.
    /// - A word is what it is by its place. (ex: a field named `map` isn't the keyword)
    pub(crate) fn find(&self, path: &Path, offset: usize) -> Option<Doc> {
        let source: &str = self.index.file(path)?.source();
        let (span, kind): (Span, TokenKind) =
            SemanticTokenizer::new(self.index).token_at(path, offset)?;
        let word: &str = span.text(source);
        let (form, text): (&str, String) = match kind {
            TokenKind::Type => (word, self.built_in(word)?.to_string()),
            TokenKind::Keyword => {
                let (form, text): (&str, &str) = self.keyword(word)?;
                (form, text.to_string())
            }
            TokenKind::Decorator => (word, self.config(word)?),
            _ => return None,
        };
        Some(Doc {
            span,
            form: form.to_string(),
            text,
        })
    }

    /// Gets the description of the built-in type with the `name`.
    fn built_in(&self, name: &str) -> Option<&'static str> {
        GeneralType::from_name(name)
            .map(GeneralType::description)
            .or_else(|| IntegerType::from_name(name).map(IntegerType::description))
            .or_else(|| FloatType::from_name(name).map(FloatType::description))
            .or_else(|| ProbabilityType::from_name(name).map(ProbabilityType::description))
            .or_else(|| TimeType::from_name(name).map(TimeType::description))
    }

    /// Gets the form & the description of the `keyword`.
    fn keyword(&self, keyword: &str) -> Option<(&'static str, &'static str)> {
        Some(match keyword {
            ImportTree::KEYWORD => (
                "import mod.path.Type;",
                "Imports a type of another schema file, by its mod path & its name.",
            ),
            ImportTree::AS_KEYWORD => (
                "import mod.path.Type as Name;",
                "Uses an imported type by the name after `as`.",
            ),
            StructTree::KEYWORD => ("struct", "A list of fields that are found by their place."),
            MessageTree::KEYWORD => (
                "message",
                "A list of fields that are found by their tag numbers.",
            ),
            EnumTree::KEYWORD => ("enum", "One of a list of cases, by its tag number."),
            VariantTree::KEYWORD => (
                "variant",
                "One of a list of cases, each with a value of its type.",
            ),
            ServiceTree::KEYWORD => (
                "service",
                "A list of calls, each with a request & a response.",
            ),
            TypeDecTree::DEPRECATED_KEYWORD => (
                "deprecated",
                "A type, a field, a case or a call that shouldn't be used anymore.",
            ),
            ConfigTree::KEYWORD => (
                "config name = value;",
                "Gives a generator a setting. (ex: `config rust.name = \"Node\";`)",
            ),
            ReservedTree::KEYWORD => (
                "reserved 1, 4 to 6, name;",
                "Keeps tag numbers & names from being used again, like those of a removed field.",
            ),
            ReservedItemTree::TO_KEYWORD => (
                "reserved 4 to 6;",
                "The tag numbers from the first to the last, both included.",
            ),
            TypeTagTree::BOX_KEYWORD => (
                "box T",
                "Holds a value apart from the type that holds it, so a type can hold itself.",
            ),
            TypeTagTree::SET_KEYWORD => {
                ("set<T>", "Any number of values of `T`, each at most once.")
            }
            TypeTagTree::MAP_KEYWORD => ("map<K, V>", "Keys of `K`, each with a value of `V`."),
            TypeTagTree::OPTION_KEYWORD => ("option<T>", "A value of `T`, or no value."),
            TypeTagTree::FIXED_KEYWORD => (
                "fixed<P, S>",
                "A decimal of `P` digits, `S` of them after the point.",
            ),
            ServiceCallTree::RETURNS_KEYWORD => (
                "call: Request returns Response;",
                "The type of the response of a call.",
            ),
            _ => return None,
        })
    }

    /// Gets the description of the config with the `name`, which a generator reads.
    fn config(&self, name: &str) -> Option<String> {
        Language::ALL
            .iter()
            .find(|language: &&Language| language.name_config() == name)
            .map(|language: &Language| {
                format!("The name of the element in the {} code.", language.name())
            })
    }
}
