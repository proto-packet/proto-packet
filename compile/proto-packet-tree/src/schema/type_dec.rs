use crate::{
    Enum, Message, Options, Struct, TypeNameRef, TypeTag, Variant, WithComments, WithOptions,
    WithTypeName,
};

/// A type declaration.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub enum TypeDec {
    /// A struct.
    Struct(Struct),

    /// A message.
    Message(Message),

    /// An enum.
    Enum(Enum),

    /// A variant.
    Variant(Variant),
}

impl From<Struct> for TypeDec {
    fn from(structure: Struct) -> Self {
        Self::Struct(structure)
    }
}

impl From<Message> for TypeDec {
    fn from(message: Message) -> Self {
        Self::Message(message)
    }
}

impl From<Enum> for TypeDec {
    fn from(enumeration: Enum) -> Self {
        Self::Enum(enumeration)
    }
}

impl From<Variant> for TypeDec {
    fn from(variant: Variant) -> Self {
        Self::Variant(variant)
    }
}

impl TypeDec {
    //! Type Tags

    /// Gets the mutable type tags of the members.
    pub fn type_tags_mut(&mut self) -> impl Iterator<Item = &mut TypeTag> {
        let type_tags: Box<dyn Iterator<Item = &mut TypeTag>> = match self {
            Self::Struct(structure) => Box::new(structure.type_tags_mut()),
            Self::Message(message) => Box::new(message.type_tags_mut()),
            Self::Enum(_) => Box::new(std::iter::empty()),
            Self::Variant(variant) => Box::new(variant.type_tags_mut()),
        };
        type_tags
    }
}

impl WithTypeName for TypeDec {
    fn type_name(&self) -> TypeNameRef<'_> {
        match self {
            Self::Struct(structure) => structure.type_name(),
            Self::Message(message) => message.type_name(),
            Self::Enum(enumeration) => enumeration.type_name(),
            Self::Variant(variant) => variant.type_name(),
        }
    }
}

impl WithComments for TypeDec {
    fn comments(&self) -> &[String] {
        match self {
            Self::Struct(structure) => structure.comments(),
            Self::Message(message) => message.comments(),
            Self::Enum(enumeration) => enumeration.comments(),
            Self::Variant(variant) => variant.comments(),
        }
    }

    fn add_comment<S>(&mut self, comment: S)
    where
        S: Into<String>,
    {
        match self {
            Self::Struct(structure) => structure.add_comment(comment),
            Self::Message(message) => message.add_comment(comment),
            Self::Enum(enumeration) => enumeration.add_comment(comment),
            Self::Variant(variant) => variant.add_comment(comment),
        }
    }
}

impl WithOptions for TypeDec {
    fn options(&self) -> &Options {
        match self {
            Self::Struct(structure) => structure.options(),
            Self::Message(message) => message.options(),
            Self::Enum(enumeration) => enumeration.options(),
            Self::Variant(variant) => variant.options(),
        }
    }

    fn set_options(&mut self, options: Options) {
        match self {
            Self::Struct(structure) => structure.set_options(options),
            Self::Message(message) => message.set_options(options),
            Self::Enum(enumeration) => enumeration.set_options(options),
            Self::Variant(variant) => variant.set_options(options),
        }
    }
}
