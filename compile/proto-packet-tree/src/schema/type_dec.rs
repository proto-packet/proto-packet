use crate::{
    Config, Enum, Message, QualifiedName, Service, Struct, TypeNameRef, TypeTag, Variant,
    WithComments, WithConfig, WithDeprecated, WithTypeName,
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

    /// A service.
    Service(Service),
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

impl From<Service> for TypeDec {
    fn from(service: Service) -> Self {
        Self::Service(service)
    }
}

impl TypeDec {
    //! Properties

    /// Gets the keyword of the kind of the type declaration. (ex: `struct`)
    #[must_use]
    pub const fn keyword(&self) -> &'static str {
        match self {
            Self::Struct(_) => "struct",
            Self::Message(_) => "message",
            Self::Enum(_) => "enum",
            Self::Variant(_) => "variant",
            Self::Service(_) => "service",
        }
    }
}

impl TypeDec {
    //! Type Tags

    /// Maps the type tag of each member with the `map` function.
    ///
    /// # Note
    /// - A member is a field, a case, or the request or the response of a call.
    /// - The `map` function gets the name of the type, the name of the member and its type tag.
    ///
    /// # Errors
    /// Returns the first error of the `map` function without changing the type declaration.
    pub fn try_map_type_tags<E, F>(&mut self, map: F) -> Result<(), E>
    where
        F: FnMut(TypeNameRef<'_>, &str, &TypeTag) -> Result<TypeTag, E>,
    {
        match self {
            Self::Struct(structure) => structure.try_map_type_tags(map),
            Self::Message(message) => message.try_map_type_tags(map),
            Self::Enum(_) => Ok(()),
            Self::Variant(variant) => variant.try_map_type_tags(map),
            Self::Service(service) => service.try_map_type_tags(map),
        }
    }

    /// Collects the mapped type tag of each member into `mapped`.
    pub(crate) fn collect_type_tags<E, F>(
        &self,
        map: &mut F,
        mapped: &mut Vec<TypeTag>,
    ) -> Result<(), E>
    where
        F: FnMut(TypeNameRef<'_>, &str, &TypeTag) -> Result<TypeTag, E>,
    {
        match self {
            Self::Struct(structure) => structure.collect_type_tags(map, mapped),
            Self::Message(message) => message.collect_type_tags(map, mapped),
            Self::Enum(_) => Ok(()),
            Self::Variant(variant) => variant.collect_type_tags(map, mapped),
            Self::Service(service) => service.collect_type_tags(map, mapped),
        }
    }

    /// Sets the type tag of each member from `mapped`.
    pub(crate) fn apply_type_tags(&mut self, mapped: &mut impl Iterator<Item = TypeTag>) {
        match self {
            Self::Struct(structure) => structure.apply_type_tags(mapped),
            Self::Message(message) => message.apply_type_tags(mapped),
            Self::Enum(_) => {}
            Self::Variant(variant) => variant.apply_type_tags(mapped),
            Self::Service(service) => service.apply_type_tags(mapped),
        }
    }
}

impl TypeDec {
    //! Sub-Services

    /// Maps the name of the service of each sub-service with the `map` function.
    ///
    /// # Note
    /// - Only a service has sub-services.
    /// - The `map` function gets the name of the type, the name of the sub-service and the name of
    ///   its service.
    ///
    /// # Errors
    /// Returns the first error of the `map` function without changing the type declaration.
    pub fn try_map_sub_services<E, F>(&mut self, map: F) -> Result<(), E>
    where
        F: FnMut(TypeNameRef<'_>, &str, &QualifiedName) -> Result<QualifiedName, E>,
    {
        match self {
            Self::Struct(_) | Self::Message(_) | Self::Enum(_) | Self::Variant(_) => Ok(()),
            Self::Service(service) => service.try_map_sub_services(map),
        }
    }

    /// Collects the mapped service name of each sub-service into `mapped`.
    pub(crate) fn collect_sub_services<E, F>(
        &self,
        map: &mut F,
        mapped: &mut Vec<QualifiedName>,
    ) -> Result<(), E>
    where
        F: FnMut(TypeNameRef<'_>, &str, &QualifiedName) -> Result<QualifiedName, E>,
    {
        match self {
            Self::Struct(_) | Self::Message(_) | Self::Enum(_) | Self::Variant(_) => Ok(()),
            Self::Service(service) => service.collect_sub_services(map, mapped),
        }
    }

    /// Sets the service name of each sub-service from `mapped`.
    pub(crate) fn apply_sub_services(&mut self, mapped: &mut impl Iterator<Item = QualifiedName>) {
        if let Self::Service(service) = self {
            service.apply_sub_services(mapped);
        }
    }
}

impl WithTypeName for TypeDec {
    fn type_name(&self) -> TypeNameRef<'_> {
        match self {
            Self::Struct(structure) => structure.type_name(),
            Self::Message(message) => message.type_name(),
            Self::Enum(enumeration) => enumeration.type_name(),
            Self::Variant(variant) => variant.type_name(),
            Self::Service(service) => service.type_name(),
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
            Self::Service(service) => service.comments(),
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
            Self::Service(service) => service.add_comment(comment),
        }
    }
}

impl WithConfig for TypeDec {
    fn config(&self) -> &Config {
        match self {
            Self::Struct(structure) => structure.config(),
            Self::Message(message) => message.config(),
            Self::Enum(enumeration) => enumeration.config(),
            Self::Variant(variant) => variant.config(),
            Self::Service(service) => service.config(),
        }
    }

    fn set_config(&mut self, config: Config) {
        match self {
            Self::Struct(structure) => structure.set_config(config),
            Self::Message(message) => message.set_config(config),
            Self::Enum(enumeration) => enumeration.set_config(config),
            Self::Variant(variant) => variant.set_config(config),
            Self::Service(service) => service.set_config(config),
        }
    }
}

impl WithDeprecated for TypeDec {
    fn is_deprecated(&self) -> bool {
        match self {
            Self::Struct(structure) => structure.is_deprecated(),
            Self::Message(message) => message.is_deprecated(),
            Self::Enum(enumeration) => enumeration.is_deprecated(),
            Self::Variant(variant) => variant.is_deprecated(),
            Self::Service(service) => service.is_deprecated(),
        }
    }

    fn set_deprecated(&mut self, is_deprecated: bool) {
        match self {
            Self::Struct(structure) => structure.set_deprecated(is_deprecated),
            Self::Message(message) => message.set_deprecated(is_deprecated),
            Self::Enum(enumeration) => enumeration.set_deprecated(is_deprecated),
            Self::Variant(variant) => variant.set_deprecated(is_deprecated),
            Self::Service(service) => service.set_deprecated(is_deprecated),
        }
    }
}
