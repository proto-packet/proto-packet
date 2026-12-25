use crate::{Codec, CodecError, Place};
use lex::parser::Parser;
use proto_packet_parse::{Kind, ParseError, TypeTagTree, parser};
use proto_packet_tree::{QualifiedName, TypeDec, TypeTag};
use proto_packet_validate::{SchemaFileValidator, ValidateError};

impl Codec<'_> {
    //! Type Tags

    /// Gets the type tag with the `text`. (ex: `[]deck.cards.Card`)
    ///
    /// # Note
    /// - A named type has its mod path.
    ///
    /// # Errors
    /// Returns an error if the `text` isn't a type, or has a type the project doesn't have.
    pub fn type_tag(&self, text: &str) -> Result<TypeTag, CodecError> {
        self.parse_type_tag(text)
            .map_err(|message: String| CodecError::new(Place::Whole, message))
    }

    /// Parses the `text` of a type tag, or returns the message of its error.
    fn parse_type_tag(&self, text: &str) -> Result<TypeTag, String> {
        let mut p: Parser<'_, Kind> = parser(text);
        let tree: TypeTagTree =
            TypeTagTree::parse(&mut p).map_err(|error: ParseError| error.message(text))?;
        if !p.check(Kind::EndOfFile) {
            return Err(format!(
                "expected the end of the type, found `{}`",
                p.text(p.peek().span())
            ));
        }
        let type_tag: TypeTag = SchemaFileValidator::new(text, &[])
            .validate_type_tag(&tree)
            .map_err(|error: ValidateError| self.with_suggestion(&error, error.label().as_str()))?;
        self.check_type_tag(&type_tag)?;
        Ok(type_tag)
    }

    /// Checks that the project has each named type of the `type_tag`.
    fn check_type_tag(&self, type_tag: &TypeTag) -> Result<(), String> {
        match type_tag {
            TypeTag::Named(name) => self
                .type_dec(name)
                .map(|_| ())
                .map_err(|message: String| self.with_suggestion(&message, &self.suggestion(name))),
            TypeTag::List { base }
            | TypeTag::Array { base, .. }
            | TypeTag::Set { base }
            | TypeTag::Option { base } => self.check_type_tag(base),
            TypeTag::Map { key, value } => {
                self.check_type_tag(key)?;
                self.check_type_tag(value)
            }
            _ => Ok(()),
        }
    }

    /// Gets the suggestion of the types with the type name of the `name`, if there are any.
    fn suggestion(&self, name: &QualifiedName) -> String {
        let names: Vec<String> = self
            .project()
            .all_type_decs()
            .filter(|(other, type_dec): &(QualifiedName, &TypeDec)| {
                !matches!(type_dec, TypeDec::Service(_))
                    && other.to_ref().type_name() == name.to_ref().type_name()
            })
            .map(|(other, _): (QualifiedName, &TypeDec)| format!("`{other}`"))
            .collect();
        if names.is_empty() {
            String::default()
        } else {
            format!("did you mean {}?", names.join(" or "))
        }
    }

    /// Gets the `message` of an error with its `suggestion`, if it has one.
    fn with_suggestion<M>(&self, message: &M, suggestion: &str) -> String
    where
        M: ToString,
    {
        if suggestion.is_empty() {
            message.to_string()
        } else {
            format!("{}, {suggestion}", message.to_string())
        }
    }
}
